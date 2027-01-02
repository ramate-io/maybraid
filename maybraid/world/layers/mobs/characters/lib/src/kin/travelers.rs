//! Player variants of the painted Kin atlas. Keep the GLB as the source of
//! geometry and pigment. The binding, regions and fitted trims live alongside it.
use super::{
	gpu::{Binding, JOINTS},
	parts::{Paint, Part},
	runtime::Request,
	Assemble, Cut, KinPreview, KinRecipe,
};
use crate::{
	CharacterAppearance, CharacterComponents, ConceptSpecies, Layers, LocomotionCapsule, RigNode,
};
use bevy::{
	asset::{io::Reader, AssetLoader, LoadContext, LoadState, RenderAssetUsages},
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
	prelude::*,
};
use character_items::{ClothingKind, ItemColor};
use lod::scene::LodSceneLevel;
use std::io::{Cursor, Error, ErrorKind};

/// The playable mesh supplies all visible parts. Retain only the armatures
/// that animate the character and provide its socket transforms.
#[derive(Clone, Default)]
pub struct PlayerRig {
	rigs: Layers<RigNode>,
	hull: LocomotionCapsule,
}
impl PlayerRig {
	pub fn new(source: &impl CharacterComponents) -> Self {
		Self {
			rigs: source.rig_nodes_for_level(LodSceneLevel::High),
			hull: source.locomotion_capsule(),
		}
	}
}
impl CharacterComponents for PlayerRig {
	fn rig_nodes_for_level(&self, _: LodSceneLevel) -> Layers<RigNode> {
		self.rigs.clone()
	}
	fn locomotion_capsule(&self) -> LocomotionCapsule {
		self.hull
	}
}

// IDs follow the per-vertex region byte written by travelers.py.
mod region {
	pub const SKIN: u8 = 1;
	pub const PROP: u8 = 2;
	pub const OUTER: u8 = 3;
	pub const COAT: u8 = 4;
	pub const SLEEVE: u8 = 5;
	pub const CREST: u8 = 6;
	pub const IRIS: u8 = 7;
	pub const VEST: u8 = 8;
	pub const LEG: u8 = 9;
}
use region::*;

#[derive(Asset, TypePath)]
pub(super) struct Fit {
	tailoring: Tailoring,
	skin: Handle<Binding>,
}

struct Tailoring {
	regions: Vec<u8>,
	reed: Part,
	cicada: Part,
	sash: Part,
	leaves: Part,
}

fn decode(data: &[u8]) -> Result<(Binding, Tailoring), Error> {
	let invalid = || Error::new(ErrorKind::InvalidData, "bad Kin traveler fit");
	let (header, data) = data.split_first_chunk::<8>().ok_or_else(invalid)?;
	if &header[..4] != b"FIT2" {
		return Err(invalid());
	}
	let n = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
	let end = n
		.checked_mul(8)
		.and_then(|bytes| bytes.checked_add(JOINTS * 12))
		.ok_or_else(invalid)?;
	let (skin, rest) = data.split_at_checked(end).ok_or_else(invalid)?;
	let (regions, parts) = rest.split_at_checked(n).ok_or_else(invalid)?;
	if regions.iter().any(|&id| id > LEG) {
		return Err(Error::new(ErrorKind::InvalidData, "unknown tailoring region"));
	}
	let mut cursor = Cursor::new(parts);
	let tailoring = Tailoring {
		regions: regions.to_vec(),
		reed: Part::read(&mut cursor)?,
		cicada: Part::read(&mut cursor)?,
		sash: Part::read(&mut cursor)?,
		leaves: Part::read(&mut cursor)?,
	};
	if cursor.position() != parts.len() as u64 {
		return Err(invalid());
	}
	Ok((Binding::decode(skin.to_vec())?, tailoring))
}

#[derive(Default, TypePath)]
pub(super) struct Loader;
impl AssetLoader for Loader {
	type Asset = Fit;
	type Settings = ();
	type Error = Error;
	async fn load(
		&self,
		reader: &mut dyn Reader,
		_: &(),
		ctx: &mut LoadContext<'_>,
	) -> Result<Fit, Error> {
		let mut bytes = Vec::new();
		reader.read_to_end(&mut bytes).await?;
		let (binding, tailoring) = decode(&bytes)?;
		Ok(Fit { tailoring, skin: ctx.add_labeled_asset("Skin", binding) })
	}
	fn extensions(&self) -> &[&str] {
		&["traveler"]
	}
}

#[derive(Component, Clone, Debug, PartialEq)]
pub(super) struct Traveler {
	species: ConceptSpecies,
	member: u8,
	skin: Option<Color>,
	eyes: Color,
	eye_shape: u8,
	upper: Cut,
	lower: Cut,
	dyes: [ItemColor; 2],
	muzzle: u8,
	crest: u8,
}

impl CharacterAppearance {
	/// Shared by the player, the editor, and every saved portrait. The original
	/// assembly remains the source of the animation mailbox and sockets.
	pub fn attach_kin(&self, commands: &mut Commands, root: Entity, hull: LocomotionCapsule) {
		use CharacterAppearance::*;
		if let Braidman(c) = self {
			if let Some(recipe) = c.kin {
				commands
					.entity(root)
					.insert(Assemble { recipe: recipe.fitted(&c.clothing), hull });
			}
			return;
		}
		let look = Traveler::from_appearance(self);
		commands.entity(root).insert((look, Pending { hull, source: None }));
	}
}

impl Traveler {
	fn from_appearance(appearance: &CharacterAppearance) -> Self {
		use CharacterAppearance::*;
		macro_rules! look {
			($c:expr,$skin:ident,$member:expr,$muzzle:expr,$crest:expr) => {{
				let c = $c;
				let shape = KinRecipe::dressed().fitted(&c.clothing).shape;
				let mut dyes = [ItemColor::Natural; 2];
				for &item in &c.clothing {
					let layer = usize::from(item.kind() == ClothingKind::Lower);
					dyes[layer] = c.colors.clothing_color(item);
				}
				let skin = c.colors.$skin;
				Self {
					species: appearance.species(),
					member: ($member) % 3,
					skin: (skin != default()).then(|| skin.color()),
					eyes: c.colors.eyes.color(),
					eye_shape: match appearance {
						Brodler(b) => b.eye as u8,
						Dui(_) | Lero(_) => 0,
						_ => $member,
					},
					upper: shape.upper,
					lower: shape.lower,
					dyes,
					muzzle: $muzzle,
					crest: $crest,
				}
			}};
		}
		match appearance {
			Brodler(c) => look!(c, skin, c.horns as u8, c.nose as u8, c.horns as u8),
			Dui(c) => look!(c, skin, c.nose as u8, c.nose as u8, 0),
			Lero(c) => look!(c, skin, c.mouth as u8, c.mouth as u8, 0),
			Tuberwaber(c) => look!(c, body, c.eye as u8, c.nose as u8, 0),
			Mygr(c) => look!(c, skin, c.eye as u8, c.snout as u8, 0),
			Wumbus(c) => look!(c, skin, c.eye as u8, c.snout as u8, c.horns as u8),
			Spibmom(c) => look!(c, skin, c.eye as u8, c.snout as u8, 0),
			Braidman(_) => unreachable!("Braidman uses the modular kit"),
		}
	}

	/// Offset the entire lower face together, including lip lines and markings.
	/// Feather at the bridge so that changing the nose leaves the eyes seated.
	fn muzzle_point(&self, head: Vec3, eye_y: f32, p: Vec3) -> Vec3 {
		use ConceptSpecies::*;
		let rise = (eye_y - head.y).max(0.04);
		let weight = ((eye_y - p.y) / (rise * 0.42)).clamp(0., 1.)
			* ((p.z - head.z) / (rise * 0.54)).clamp(0., 1.);
		let (width, length, drop) = match (self.species, self.muzzle) {
			(Wumbus | Mygr, 0) => (0.74, 1.19, 0.03),
			(Wumbus, _) => (1.37, 0.76, 0.2),
			(Mygr, _) => (1.24, 0.88, -0.11),
			(Spibmom, 0) => (0.82, 1.23, 0.16),
			(Spibmom, _) => (1.3, 0.83, -0.04),
			(Lero, 2) => (0.88, 1.04, 0.3),
			(_, 1) => (1.34, 0.94, 0.04),
			(_, 2) => (1.16, 1.28, 0.1),
			(_, 3) => (1.46, 1.48, -0.05),
			_ => return p,
		};
		p + weight
			* Vec3::new((p.x - head.x) * (width - 1.), -drop * rise, (p.z - head.z) * (length - 1.))
	}
	fn mesh(&self, source: &Mesh, fit: &Tailoring, binding: &Binding) -> Option<(Mesh, Paint)> {
		let regions = &fit.regions;
		if source.count_vertices() != regions.len() {
			return None;
		}

		let basic = matches!(self.upper, Cut::Reed | Cut::Cicada);
		let mut indices = Vec::new();
		let original: Vec<_> = source.indices()?.iter().collect();
		for tri in original.chunks_exact(3) {
			// Props are part of the studies only. Equipment comes from the bag.
			if (self.species == ConceptSpecies::Wumbus
				&& self.crest == 0
				&& regions[tri[0]] == CREST)
				|| regions[tri[0]] == PROP
				|| (basic && matches!(regions[tri[0]], OUTER | COAT))
			{
				continue;
			}
			indices.extend(tri.iter().map(|&i| i as u32));
		}

		let VertexAttributeValues::Float32x3(points) =
			source.attribute(Mesh::ATTRIBUTE_POSITION)?
		else {
			return None;
		};
		let mut points = points.clone();
		let head = binding.pivots[2];
		let mut eye_y = 0.;
		let mut count = 0.;
		for (p, &region) in points.iter().zip(regions) {
			if region == IRIS {
				eye_y += p[1];
				count += 1.;
			}
		}
		let eye_y = if count > 0. { eye_y / count } else { head.y + 0.1 };
		let hips = binding.pivots[0].y;
		let shoulder = binding.pivots[18].y;
		let mut colors = match source.attribute(Mesh::ATTRIBUTE_COLOR)? {
			VertexAttributeValues::Float32x4(c) => c.clone(),
			_ => return None,
		};
		let mut hide = Vec3::ZERO;
		let mut n = 0;
		for (&region, c) in regions.iter().zip(&colors) {
			if region == SKIN {
				hide += Vec3::from_array([c[0], c[1], c[2]]);
				n += 1;
			}
		}
		let linear = |c: Color| c.to_linear().to_vec4().truncate();
		let skin = self.skin.map(linear).unwrap_or(hide / n.max(1) as f32);
		// Vegetable dyes share a little indigo in the shadows.
		let [top, bottom] = self.dyes.map(|c| {
			let [r, g, b] = match c {
				ItemColor::Green => [40, 133, 125],
				ItemColor::Blue => [60, 91, 147],
				ItemColor::Dark => [65, 51, 75],
				ItemColor::Red => [193, 67, 50],
				_ => return linear(c.color()),
			};
			linear(Color::srgb_u8(r, g, b))
		});
		for (i, ([x, y, z], color)) in points.iter_mut().zip(&mut colors).enumerate() {
			let zone = regions[i];
			let joint = binding.records[i * 8];
			if joint == 2 && !matches!(zone, CREST | IRIS) {
				[*x, *y, *z] = self.muzzle_point(head, eye_y, Vec3::new(*x, *y, *z)).to_array();
			}
			// A signed bind-space distance survives interpolation across sparse
			// triangles. The fragment shader cuts a sharp, contrasting woven edge.
			let hem = match zone {
				VEST if basic => {
					let line = if self.upper == Cut::Cicada {
						hips + (shoulder - hips) * 0.41 + *x * 0.17
					} else {
						hips - *x * 0.06
					};
					Some(*y - line)
				}
				LEG if self.lower != Cut::Base => {
					Some(*y - hips * if self.lower == Cut::Reed { 0.67 } else { 0.385 })
				}
				_ => None,
			};
			let tint = match zone {
				SKIN => self.skin.map(linear),
				COAT if self.upper != Cut::Base => Some(top),
				SLEEVE if basic => Some(skin),
				SLEEVE if self.upper != Cut::Base => Some(top),
				CREST if self.crest != 0 => {
					*x = head.x + (*x - head.x) * (1. + 0.08 * self.crest as f32);
					None
				}
				IRIS => {
					*y = eye_y
						+ (*y - eye_y)
							* match self.eye_shape {
								1 => 0.68,
								2 => 1.22,
								_ => 1.,
							};
					Some(linear(self.eyes))
				}
				VEST if basic => Some(top),
				LEG if self.lower != Cut::Base => Some(bottom),
				_ => None,
			};
			if let Some(rgb) = tint {
				let shade = 0.58 + 0.46 * color[0].max(color[1]).max(color[2]).sqrt();
				*color = (rgb * shade + Vec3::new(0.008, 0.004, 0.012))
					.extend(hem.map_or(1., |d| d - if zone == LEG { 5. } else { 2. }))
					.to_array();
			}
		}
		// Sew only the equipped cuts onto the same GPU skin. No additional
		// entities, pose palettes or draw calls for trim.
		let mut records = binding.records.clone();
		let collar = match self.upper {
			Cut::Reed => Some(&fit.reed),
			Cut::Cicada => Some(&fit.cicada),
			_ => None,
		};
		let belt = matches!(self.lower, Cut::Reed | Cut::Cicada).then_some(&fit.sash);
		let leaves = (self.lower == Cut::Cicada).then_some(&fit.leaves);
		for part in [collar, belt, leaves].into_iter().flatten() {
			let base = points.len() as u32;
			points.extend_from_slice(&part.positions);
			colors.extend_from_slice(&part.colors);
			records.extend_from_slice(&part.records);
			indices.extend(part.indices.iter().map(|i| base + i));
		}
		let binding = Binding { pivots: binding.pivots, records };
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
		mesh.insert_indices(Indices::U32(indices));
		let mut paint = Paint([Mat4::IDENTITY; 2]);
		// The under-vest runs past the pelvis on these meshes. Below the
		// waist it belongs to the trousers, independent of the top's hem.
		paint.0[0].x_axis = skin.extend(hips + 0.012);
		paint.0[0].y_axis = (bottom * 0.74).extend(1.);
		binding.attach(&mut mesh).then_some((mesh, paint))
	}
}

#[derive(Component)]
pub(super) struct Pending {
	hull: LocomotionCapsule,
	source: Option<(Handle<Mesh>, Handle<Fit>)>,
}

pub(super) fn assemble(
	mut commands: Commands,
	server: Res<AssetServer>,
	fits: Res<Assets<Fit>>,
	skins: Res<Assets<Binding>>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut pending: Query<(Entity, &Traveler, &mut Pending)>,
) {
	for (root, look, mut request) in &mut pending {
		let name = format!("characters/kin/{}-{}", look.species.label(), look.member);
		let (source, fit) = request.source.get_or_insert_with(|| {
			(
				server.load(
					GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }
						.from_asset(format!("{name}.glb")),
				),
				server.load(format!("{name}.traveler")),
			)
		});
		if matches!(server.load_state(source.id()), LoadState::Failed(_))
			|| matches!(server.load_state(fit.id()), LoadState::Failed(_))
		{
			warn!("Failed to load Kin player {name}");
			commands.entity(root).remove::<(Traveler, Pending)>();
			continue;
		}
		let (Some(source), Some(fit)) = (meshes.get(&*source), fits.get(&*fit)) else { continue };
		let Some(binding) = skins.get(&fit.skin) else { continue };
		let Some((mesh, paint)) = look.mesh(source, &fit.tailoring, binding) else {
			warn!("Incompatible Kin mesh and binding for {name}");
			commands.entity(root).remove::<(Traveler, Pending)>();
			continue;
		};
		let half = request.hull.half_height();
		commands.spawn((
			Name::new(name),
			paint,
			ChildOf(root),
			Transform::from_xyz(0., -half, 0.)
				.with_scale(Vec3::splat(half + request.hull.preview_aabb().max.y)),
			Visibility::Inherited,
			KinPreview { mesh: meshes.add(mesh) },
			Request { species: look.species, member: look.member, binding: Some(fit.skin.clone()) },
		));
		commands.entity(root).remove::<Pending>();
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ConceptSpeciesConfig;

	#[test]
	fn bovine_muzzle_is_broader_shorter_and_lower_than_canine() {
		let config = ConceptSpeciesConfig::default_for(ConceptSpecies::Wumbus);
		let mut look = Traveler::from_appearance(&config.appearance().unwrap());
		let p = Vec3::new(0.06, 0.03, 0.14);
		look.muzzle = 0;
		let canine = look.muzzle_point(Vec3::ZERO, 0.11, p);
		look.muzzle = 1;
		let bovine = look.muzzle_point(Vec3::ZERO, 0.11, p);
		assert!(bovine.x > canine.x * 1.5 && bovine.z < canine.z && bovine.y < canine.y);
		assert_eq!(look.muzzle_point(Vec3::ZERO, 0.03, p), p);
	}

	#[test]
	fn all_player_studies_have_complete_binds() {
		let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../assets");
		let catalog: serde_json::Value = serde_json::from_slice(
			&std::fs::read(root.join("characters/kin/catalog.json")).unwrap(),
		)
		.unwrap();
		let mut total = 0;
		for &species in ConceptSpecies::HUMANOIDS {
			if species == ConceptSpecies::Braidman {
				continue;
			}
			let config = ConceptSpeciesConfig::default_for(species);
			let appearance = config.appearance().unwrap();
			let look = Traveler::from_appearance(&appearance);
			assert_eq!(look.species, species);
			assert_eq!(look.member, 0);
			let mut world = World::new();
			let actor = world.spawn_empty().id();
			appearance.attach_kin(&mut world.commands(), actor, config.locomotion_capsule());
			world.flush();
			assert_eq!(world.get::<Traveler>(actor), Some(&look));
			for i in 0..3 {
				let path = root.join(KinPreview::path(species, i));
				let entry = catalog
					.as_array()
					.unwrap()
					.iter()
					.find(|row| row["file"] == path.file_name().unwrap().to_str().unwrap())
					.unwrap();
				let data = std::fs::read(path.with_extension("traveler")).unwrap();
				let (binding, fit) = decode(&data).unwrap();
				let zones = &fit.regions;
				for trim in [&fit.reed, &fit.cicada, &fit.sash, &fit.leaves] {
					assert!(trim.positions.len() < 1000);
					assert!(trim.positions.iter().flatten().all(|v| v.is_finite()));
				}
				assert_eq!(entry["vertices"].as_u64().unwrap() as usize, zones.len());
				assert_eq!(binding.records.len(), zones.len() * 8);
				assert!(zones.contains(&VEST) && zones.contains(&LEG));
				for limb in [3, 6, 9, 12] {
					assert!(binding.pivots[limb].distance(binding.pivots[limb + 1]) > 0.01);
				}
				total += 1;
			}
		}
		assert_eq!(total, 21);
	}

	#[test]
	fn collars_and_sashes_follow_the_equipped_slot() {
		let config = ConceptSpeciesConfig::default_for(ConceptSpecies::Dui);
		let mut look = Traveler::from_appearance(&config.appearance().unwrap());
		let data = include_bytes!("../../../../../../../assets/characters/kin/dui-0.traveler");
		assert!(decode(&data[..data.len() - 1]).is_err());
		let (binding, fit) = decode(data).unwrap();
		let n = fit.regions.len();
		let source = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0_f32; 3]; n])
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1_f32; 4]; n])
			.with_inserted_indices(Indices::U32(vec![0, 1, 2]));
		for (upper, collar) in [
			(Cut::Base, 0),
			(Cut::Reed, fit.reed.positions.len()),
			(Cut::Cicada, fit.cicada.positions.len()),
		] {
			for (lower, waist) in [
				(Cut::Base, 0),
				(Cut::Reed, fit.sash.positions.len()),
				(Cut::Cicada, fit.sash.positions.len() + fit.leaves.positions.len()),
			] {
				look.upper = upper;
				look.lower = lower;
				let (mesh, _) = look.mesh(&source, &fit, &binding).unwrap();
				assert!(Binding::attached(&mesh));
				assert_eq!(mesh.count_vertices(), n + collar + waist);
				assert!(mesh.indices().unwrap().iter().all(|i| i < mesh.count_vertices()));
			}
		}
	}
}
