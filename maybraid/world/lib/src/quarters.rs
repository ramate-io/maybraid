//! GPU district pages shared by Discovery and the architectural playground.
mod arcade;
mod district;
mod earth;
mod garth;
mod giwa;
pub mod lod;
mod palm;
mod pebble;
pub mod planting;
pub mod port;
mod residents;
mod shells;
mod skyline;
mod stairs;
mod vane;
use bevy::prelude::*;
use building_shaders::{
	UrbanSurfaceMaterial, RECIPE_FABRIC, RECIPE_IRON, RECIPE_STONE, RECIPE_STUCCO,
	RECIPE_TERRACOTTA, RECIPE_WOOD,
};
use material_ref::MaterialRef;
use std::collections::HashMap;
use urbanization_developments::quarters::{
	CourtPlan, CourtRoom, EclipsePlan, EclipseRoom, ExchangePlan, Finish, FoldPlan, FoldRoom, Form,
	HollowPlan, HollowRoom, Instance, MeridianPlan, OrraPlan, OrraRoom, OverhangPlan, PodSkin,
	PortRoom, Quarter, QuarterKind, RainSkin, RingPlan, RingRoom, ShopFloor, VesperPlan,
	VesperRoom, View, WeirFloor, WeirPlan, Wing,
};
fn rgb(n: u32) -> Color {
	Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

// Metallic fraction, perceptual roughness and clearcoat strength.
fn smooth_finish(kind: Finish) -> Option<(f32, f32, f32)> {
	match kind {
		Finish::Matte => Some((0., 0.81, 0.)),
		Finish::Glow => Some((0., 0.5, 0.)),
		Finish::Glaze => Some((0.04, 0.37, 0.28)),
		Finish::Porcelain => Some((0.02, 0.27, 0.31)),
		_ => None,
	}
}

fn fold_mesh(skin: urbanization_developments::quarters::FoldSkin, coarse: bool) -> Mesh {
	let mut sweep = palm::Sweep::default();
	sweep.rail(skin.steps(coarse), skin.closed(), |t| skin.section(t));
	sweep.finish()
}

fn rain_mesh(skin: RainSkin, coarse: bool) -> Mesh {
	let mut sweep = palm::Sweep::default();
	sweep.rail(skin.steps(coarse), false, |t| skin.section(t));
	sweep.finish()
}

fn pod_mesh(skin: PodSkin, coarse: bool) -> Mesh {
	let mut sweep = palm::Sweep::default();
	let n = skin.steps(coarse);
	sweep.rail(n, skin.closed(), |t| skin.section(t));
	let mut mesh = sweep.finish();
	if matches!(skin, PodSkin::Mantle | PodSkin::Shade) {
		let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			unreachable!()
		};
		let paint = points
			.iter()
			.map(|&[x, y, z]| {
				if skin == PodSkin::Shade {
					// Mirror about the centre seam. Each scallop carries one repeat.
					[
						x.atan2(z).abs() * (0.9 / std::f32::consts::PI),
						if y < 4. { 1. } else { 0. },
						0.,
						1.,
					]
				} else {
					[x, y.min(1.), z, 1.]
				}
			})
			.collect::<Vec<_>>();
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, paint);
	}
	mesh
}

fn shape(form: Form) -> Mesh {
	match form {
		Form::Arc { degrees, inner } => earth::arc(degrees, inner),
		Form::Palm(skin) => palm::skin(skin),
		Form::Fold(skin) => fold_mesh(skin, false),
		Form::Rain(skin) => rain_mesh(skin, false),
		Form::Hull(skin) => port::hull(skin, false),
		Form::Firmament => earth::firmament(),
		Form::Pod(skin) => pod_mesh(skin, false),
		Form::Shard => earth::shard(),
		Form::Horn(skin) => earth::horn(skin, false),
		Form::Batter(top) => earth::batter(top as f32 / 100.),
		Form::Vault => earth::vault(),
		Form::Giwa(part) => giwa::roof(part),
		Form::Block => Cuboid::default().into(),
		Form::Runner => {
			let mut mesh = Mesh::from(Cuboid::default());
			let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				unreachable!()
			};
			let paint =
				points.iter().map(|&[x, _, z]| [z + 0.5, x + 0.5, 0., 1.]).collect::<Vec<_>>();
			mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, paint);
			mesh
		}
		Form::Blade => shells::shell(true),
		Form::Crown => shells::crown(),
		Form::Boulder => shells::shell(false),
		Form::Ledge => earth::ledge(),
		Form::RiverHouse => pebble::mesh(false),
		Form::SunVane(skin) => vane::leaf(skin),
		Form::Arcade(kind) => arcade::mesh(kind),
		Form::Awning => shells::awning(),
		Form::Ware(kind) => shells::ware(kind, 20),
		Form::Sail(rise) => shells::sail(rise as f32 / 100.),
		Form::Ring(tube) => {
			let r = tube as f32 / 1000.;
			Torus::new(1. - r, 1. + r)
				.mesh()
				.major_resolution(48)
				.minor_resolution(10)
				.build()
		}
		Form::Ellipsoid => Sphere::new(1.).mesh().uv(24, 14),
		Form::Frustum(top) => {
			ConicalFrustum { radius_top: top as f32 / 1000., radius_bottom: 1., height: 1. }
				.mesh()
				.resolution(24)
				.build()
		}
	}
}

fn upright(p: &Instance) -> bool {
	let kind = p.finish_kind();
	let upright = kind == Finish::Wood
		&& p.scale.y > 1.35 * p.scale.x.max(p.scale.z)
		&& (p.rotation * Vec3::Y).y.abs() > 0.85;
	upright
}
fn smooth_material(
	kind: Finish,
	base: Color,
	(metal, rough, coat): (f32, f32, f32),
) -> StandardMaterial {
	// Smooth finishes use the hardware PBR path. There is no
	// height intersection or relief normal on the glazed ceramic.
	let mut mat = StandardMaterial { base_color: base, ..default() };
	if kind == Finish::Porcelain {
		// Light passes through the fired insert. Keep its depth in the opaque patch pass.
		mat.diffuse_transmission = 0.37;
	}
	if kind == Finish::Glow {
		mat.emissive = base.to_linear() * 5.;
	}
	mat.metallic = metal;
	mat.perceptual_roughness = rough;
	mat.clearcoat = coat;
	mat.clearcoat_perceptual_roughness = 0.18;
	mat
}
fn surface_material(
	p: &Instance,
	upright: bool,
	site: Transform,
	field: &Option<Handle<Image>>,
) -> UrbanSurfaceMaterial {
	let kind = p.finish_kind();
	let base = rgb(p.finish);
	let recipe = match kind {
		Finish::Brass | Finish::Alloy | Finish::BandedAlloy => RECIPE_IRON,
		Finish::Stone
		| Finish::Marble
		| Finish::RiverRock
		| Finish::RiverGravel
		| Finish::RiverBoulder
		| Finish::Outcrop
		| Finish::Ashlar
		| Finish::Basalt
		| Finish::Tessera
		| Finish::Flagstone
		| Finish::StreetFlags
		| Finish::MarketFlags
		| Finish::Pavers => RECIPE_STONE,
		Finish::Wood => RECIPE_WOOD,
		Finish::Tile | Finish::Enamel => RECIPE_TERRACOTTA,
		Finish::Cloth | Finish::Linen | Finish::Sailcloth | Finish::Brocade => RECIPE_FABRIC,
		_ => RECIPE_STUCCO,
	};
	let accent = match kind {
		Finish::Cloth => rgb(0xcca86e),
		Finish::Marble => rgb(0x604e50),
		Finish::Tessera => rgb(0xdbab60),
		Finish::Brass => rgb(0x497264),
		Finish::Alloy | Finish::BandedAlloy => rgb(0x8e5031),
		Finish::WornLime => {
			let c = base.to_linear();
			Color::linear_rgb(0.38 * c.red, 0.27 * c.green, 0.19 * c.blue)
		}
		_ => Color::from(base.to_linear() * 0.52),
	};
	let roughness = match kind {
		Finish::Lacquer => 0.49,
		Finish::Brass => 0.41,
		Finish::Alloy | Finish::BandedAlloy => 0.54,
		_ => 0.,
	};
	// Recipe scalar four selects the stone cut or timber grain.
	let profile = match kind {
		Finish::RiverRock | Finish::RiverGravel => 8.,
		Finish::Outcrop => 9.,
		Finish::RiverBoulder => 10.,
		Finish::Marble => 1.,
		Finish::Ashlar => 2.,
		Finish::Basalt => 3.,
		Finish::Tessera => 4.,
		Finish::Flagstone | Finish::StreetFlags => 5.,
		Finish::Brocade => 3.,
		Finish::Pavers => 6.,
		Finish::MarketFlags => 7.,
		Finish::Nacre => 8.,
		Finish::HullPaint => 9.,
		Finish::Enamel => 1.,
		Finish::Cast | Finish::Linen => 1.,
		Finish::Frit | Finish::Sailcloth => 2.,
		Finish::Window => 3.,
		Finish::CollectorPane => 4.,
		Finish::Pool => 5.,
		Finish::Slate => 6.,
		Finish::Spill => 7.,
		_ if upright => 1.,
		_ => 0.,
	};
	let parameters = if matches!(kind, Finish::RiverRock | Finish::RiverGravel) {
		Vec2::new(if kind == Finish::RiverRock { 0.355 } else { 0.191 }, 0.)
	} else if kind == Finish::WornLime {
		// Smaller flakes, more exposed clay. The existing lime height and
		// pigment functions read the same two controls.
		Vec2::new(0.48, 0.89)
	} else if matches!(kind, Finish::Pavers | Finish::MarketFlags) {
		(site.rotation * Vec3::X).xz()
	} else {
		Vec2::ZERO
	};
	let mut surface = UrbanSurfaceMaterial::from_material_ref(
		&MaterialRef::named(recipe).with_palette([base, accent]).with_scalars([
			roughness,
			parameters.x,
			parameters.y,
			profile,
		]),
	);
	// Select the original relief and sky bounce per finish. The district
	// field switches iron to brushed sheet and low flags to court paving.
	let weathered = matches!(kind, Finish::BandedAlloy | Finish::WornLime | Finish::StreetFlags);
	if let Some(map) = field.as_ref().filter(|_| !weathered) {
		surface.params.site = site.translation.extend(1. / district::SPAN);
		surface.district = Some(map.clone());
	}
	surface
}
#[derive(bevy::ecs::system::SystemParam)]
pub struct Kit<'w> {
	patch_smooth: ResMut<'w, Assets<lod::Smooth>>,
	patch_surfaces: ResMut<'w, Assets<lod::Surface>>,
	pub scene: ResMut<'w, lod::Scene>,
	adapter: Res<'w, bevy::render::renderer::RenderAdapter>,
	device: Res<'w, bevy::render::renderer::RenderDevice>,
	images: ResMut<'w, Assets<Image>>,
	meshes: ResMut<'w, Assets<Mesh>>,
	surfaces: ResMut<'w, Assets<UrbanSurfaceMaterial>>,
	smooth: ResMut<'w, Assets<StandardMaterial>>,
}
// The district and all its active storeys share the same asset handles.
#[derive(Default)]
pub struct Palette {
	root: Option<Entity>,
	collision: bool,
	pub catalog: lod::Catalog,
	field: Option<Handle<Image>>,
	meshes: HashMap<Form, Handle<Mesh>>,
	surfaces: HashMap<(u32, bool), Handle<UrbanSurfaceMaterial>>,
	polished: HashMap<u32, Handle<StandardMaterial>>,
}

impl Kit<'_> {
	pub fn place(
		&mut self,
		commands: &mut Commands,
		site: Transform,
		q: &Quarter,
		kind: QuarterKind,
		palette: &mut Palette,
	) -> Entity {
		let field = (q.hollow.is_some()
			|| matches!(
				kind,
				QuarterKind::PalmCourt
					| QuarterKind::LoomGate
					| QuarterKind::BlackWeir
					| QuarterKind::Exchange
					| QuarterKind::Fold
					| QuarterKind::Raincourt
					| QuarterKind::Choir
					| QuarterKind::Meridian
					| QuarterKind::Eclipse
					| QuarterKind::Sanctuary
					| QuarterKind::Housing(_)
					| QuarterKind::SpireCourt(_)
					| QuarterKind::HangingCloisters(_)
					| QuarterKind::Garth(_)
					| QuarterKind::Halles
					| QuarterKind::Bourse
					| QuarterKind::IronHall
			))
		.then(|| self.images.add(district::bake(q, site.rotation)));
		*palette = Palette { field, ..default() };
		let root = commands.spawn((site, Visibility::default())).id();
		if kind != QuarterKind::OldCity || q.hollow.is_some() {
			palette.catalog.enable(&self.adapter, &self.device, kind);
		}
		palette.root = Some(root);
		palette.collision =
			std::env::var_os("MAYBRAID_QUARTER_ROUTE").is_some() || !self.scene.preview;
		self.populate(commands, site, q, root, palette);
		root
	}

	fn populate(
		&mut self,
		commands: &mut Commands,
		site: Transform,
		q: &Quarter,
		root: Entity,
		palette: &mut Palette,
	) {
		if palette.collision {
			collision(commands, q, root);
		}
		if palette.catalog.enabled {
			self.add_page(commands, site, q, root, palette);
		} else {
			let Palette { meshes, surfaces, polished, field, .. } = palette;
			for p in &q.parts {
				let mesh = meshes.entry(p.form).or_insert_with(|| {
					self.meshes.add(if field.is_some() && p.form == Form::Crown {
						palm::spray()
					} else {
						shape(p.form)
					})
				});
				let mut entity = commands.spawn((
					ChildOf(root),
					Mesh3d(mesh.clone()),
					Transform { translation: p.center, scale: p.scale, rotation: p.rotation },
				));
				let kind = p.finish_kind();

				if let Some((metal, rough, coat)) = smooth_finish(kind) {
					let handle = polished.entry(p.finish).or_insert_with(|| {
						self.smooth.add(smooth_material(kind, rgb(p.finish), (metal, rough, coat)))
					});
					entity.insert(MeshMaterial3d(handle.clone()));
				} else {
					let upright = upright(p);
					let handle = surfaces.entry((p.finish, upright)).or_insert_with(|| {
						self.surfaces.add(surface_material(p, upright, site, field))
					});
					entity.insert(MeshMaterial3d(handle.clone()));
				}
			}
		}
		for lamp in &q.lamps {
			commands.spawn((
				ChildOf(root),
				Transform::from_translation(lamp.at),
				PointLight {
					color: rgb(lamp.color),
					intensity: lamp.intensity,
					range: lamp.range,
					..default()
				},
			));
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Address {
	Weir(WeirFloor),
	Court(CourtRoom),
	Shop(ShopFloor),
	Fold(FoldRoom),
	Orra(OrraRoom),
	Vesper(VesperRoom),
	Port(PortRoom),
	Eclipse(EclipseRoom),
	Ring(RingRoom),
	Overhang(Wing),
	Hollow(HollowRoom),
	Garth(urbanization_developments::quarters::GarthRoom),
}

#[derive(Default, Component)]
pub struct District {
	skyline: bool,
	pub root: Option<Entity>,
	pub palette: Palette,
	pub weir: Option<Box<WeirPlan>>,
	pub court: Option<Box<CourtPlan>>,
	pub exchange: Option<Box<ExchangePlan>>,
	pub fold: Option<Box<FoldPlan>>,
	pub orra: Option<Box<OrraPlan>>,
	pub vesper: Option<Box<VesperPlan>>,
	pub ports: Option<Box<MeridianPlan>>,
	pub eclipse: Option<EclipsePlan>,
	pub ring: Option<RingPlan>,
	pub overhang: Option<OverhangPlan>,
	pub hollow: Option<HollowPlan>,
	pub garth: Option<Box<urbanization_developments::quarters::GarthRooms>>,
	pub floors: HashMap<Address, Entity>,
	pub storeys: stairs::Storeys,
}

impl District {
	fn retire(&self, commands: &mut Commands, kit: &mut Kit) {
		if let Some(root) = self.root {
			commands.entity(root).despawn();
			kit.scene.remove(root);
		}
		for page in self.floors.values() {
			kit.scene.remove(*page);
		}
	}
	fn take_plans(&mut self, q: &mut Quarter) {
		self.court = q.court.take();
		self.exchange = q.exchange.take();
		self.weir = q.weir.take();
		self.fold = q.fold.take();
		self.orra = q.orra.take();
		self.vesper = q.vesper.take();
		self.ports = q.ports.take();
		self.eclipse = q.eclipse.take();
		self.ring = q.ring.take();
		self.overhang = q.overhang.take();
		self.hollow = q.hollow.take();
		self.garth = q.garth.take();
	}

	pub fn select_interiors(
		&mut self,
		commands: &mut Commands,
		kit: &mut Kit,
		site: Transform,
		eye: Vec3,
	) {
		let Some(root) = self.root else {
			return;
		};
		let mut selected: Vec<Address> = if let Some(plan) = self.weir.as_ref() {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|k| if let Address::Weir(id) = k { Some(*id) } else { None })
				.collect();
			let floors = if self.palette.catalog.enabled {
				plan.prefetch(eye, &previous)
			} else {
				plan.select(eye, &previous)
			};
			floors.into_iter().map(Address::Weir).collect()
		} else if let Some(plan) = &self.exchange {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Shop(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Shop).collect()
		} else if let Some(plan) = &self.fold {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Fold(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Fold).collect()
		} else if let Some(plan) = &self.hollow {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Hollow(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Hollow).collect()
		} else if let Some(plan) = &self.overhang {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Overhang(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Overhang).collect()
		} else if let Some(plan) = &self.ring {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Ring(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Ring).collect()
		} else if let Some(plan) = &self.eclipse {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Eclipse(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Eclipse).collect()
		} else if let Some(plan) = &self.ports {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Port(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Port).collect()
		} else if let Some(plan) = &self.vesper {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Vesper(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Vesper).collect()
		} else if let Some(plan) = &self.orra {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Orra(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Orra).collect()
		} else if let Some(plan) = &self.court {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Court(k) = id { Some(*k) } else { None })
				.collect();
			plan.select(eye, &previous).into_iter().map(Address::Court).collect()
		} else {
			Vec::new()
		};
		if let Some(plan) = &self.garth {
			let previous: Vec<_> = self
				.floors
				.keys()
				.filter_map(|id| if let Address::Garth(k) = id { Some(*k) } else { None })
				.collect();
			selected.extend(plan.select(eye, &previous).into_iter().map(Address::Garth));
		}
		self.floors.retain(|id, entity| {
			if selected.contains(id) {
				return true;
			}
			self.storeys.remove(*entity);
			kit.scene.remove(*entity);
			commands.entity(*entity).despawn();
			false
		});
		for id in selected {
			let std::collections::hash_map::Entry::Vacant(slot) = self.floors.entry(id) else {
				continue;
			};
			let detail = match id {
				Address::Weir(key) => {
					let Some(plan) = &self.weir else { continue };
					plan.detail(key)
				}
				Address::Shop(key) => {
					let Some(plan) = &self.exchange else { continue };
					plan.detail(key)
				}
				Address::Fold(key) => {
					let Some(plan) = &self.fold else { continue };
					plan.detail(key)
				}
				Address::Garth(key) => {
					let Some(plan) = &self.garth else { continue };
					plan.detail(key)
				}
				Address::Hollow(key) => {
					let Some(plan) = &self.hollow else { continue };
					plan.detail(key)
				}
				Address::Overhang(key) => {
					let Some(plan) = self.overhang else { continue };
					plan.detail(key)
				}
				Address::Ring(key) => {
					let Some(plan) = &self.ring else { continue };
					plan.detail(key)
				}
				Address::Eclipse(key) => {
					let Some(plan) = &self.eclipse else { continue };
					plan.detail(key)
				}
				Address::Port(key) => {
					let Some(plan) = &self.ports else { continue };
					plan.detail(key)
				}
				Address::Vesper(key) => {
					let Some(plan) = &self.vesper else { continue };
					plan.detail(key)
				}
				Address::Orra(key) => {
					let Some(plan) = &self.orra else { continue };
					plan.detail(key)
				}
				Address::Court(key) => {
					let Some(plan) = &self.court else { continue };
					plan.detail(key)
				}
			};
			let floor = commands
				.spawn((ChildOf(root), Transform::default(), Visibility::default()))
				.id();
			kit.populate(commands, site, &detail, floor, &mut self.palette);
			self.storeys.add(floor, &detail);
			slot.insert(floor);
		}
	}
}

// Match the five-degree tessellation in earth::arc. Keep the hole open for
// the stairs. A solid cylinder here would seal every well in Vesper.
fn arc_deck(
	part: &Instance,
	degrees: u16,
	inner: u8,
	vertices: &mut Vec<Vec3>,
	indices: &mut Vec<[u32; 3]>,
) {
	let up = (part.rotation * Vec3::Z).y;
	if up.abs() < 0.999
		|| part.scale.z < 0.08
		|| part.scale.x * (1. - inner as f32 * 0.01) < 0.35
		|| degrees == 0
	{
		return;
	}
	let n = degrees.div_ceil(5);
	for i in 0..=n {
		let theta = (i as f32 / n as f32 - 0.5) * (degrees as f32).to_radians();
		let (x, y) = theta.sin_cos();
		let a = vertices.len() as u32;
		for radius in [inner as f32 * 0.01, 1.] {
			let local = part.scale * Vec3::new(x * radius, y * radius, 0.5 * up.signum());
			vertices.push(part.center + part.rotation * local);
		}
		if i > 0 {
			let mut pair = [[a - 2, a, a - 1], [a, a + 1, a - 1]];
			if up < 0. {
				for face in &mut pair {
					face.swap(1, 2);
				}
			}
			indices.extend(pair);
		}
	}
}

// The exterior owns load-bearing plates even while furnishings and stair
// flights stream independently. Keep openings in curved balconies and bridges.
fn curved_structure(
	part: &Instance,
	mesh: Mesh,
	vertices: &mut Vec<Vec3>,
	faces: &mut Vec<[u32; 3]>,
) {
	let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
		mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	else {
		return;
	};
	let Some(indices) = mesh.indices() else { return };
	let base = vertices.len() as u32;
	vertices.extend(
		points
			.iter()
			.map(|&p| part.center + part.rotation * (part.scale * Vec3::from(p))),
	);
	let mut indices = indices.iter();
	while let (Some(a), Some(b), Some(c)) = (indices.next(), indices.next(), indices.next()) {
		faces.push([a, b, c].map(|i| base + i as u32));
	}
}

fn collision(commands: &mut Commands, q: &Quarter, owner: Entity) {
	use avian3d::prelude::{Collider, RigidBody};
	use lod_avian::PhysicsInteractionLayer;
	use urbanization_developments::quarters::{FoldSkin, PalmSkin};
	let mut cells = std::collections::BTreeMap::<(i32, i32, i32), Vec<_>>::new();
	let mut add = |p: Vec3, r, shape| {
		// Avoid giant broadphase bounds spanning every storey of a tower.
		let key = (p / 8.).floor().as_ivec3();
		cells.entry((key.x, key.y, key.z)).or_default().push((p, r, shape));
	};
	stairs::collision(commands, q, owner);
	let mut vertices = Vec::new();
	let mut indices = Vec::new();

	for part in &q.parts {
		let p = part.center;
		let s = part.scale;
		let r = part.rotation;
		if let Form::Arc { degrees, inner } = part.form {
			arc_deck(part, degrees, inner, &mut vertices, &mut indices);
			continue;
		}
		if stairs::tread(q, part) || s.min_element() <= 0. {
			continue;
		}
		match part.form {
			Form::Palm(PalmSkin::Deck(deck)) => {
				for [a, b, c, d] in deck.panels() {
					let at = Vec3::new((a + b) * 0.5, -0.12, (c + d) * 0.5);
					add(
						p + r * (s * at),
						r,
						Collider::cuboid((b - a) * s.x, 0.24 * s.y, (d - c) * s.z),
					);
				}
				continue;
			}
			Form::Palm(PalmSkin::Landing)
			| Form::Fold(FoldSkin::Deck | FoldSkin::Bridge | FoldSkin::Brace | FoldSkin::Fork) => {
				curved_structure(part, shape(part.form), &mut vertices, &mut indices);
				continue;
			}
			_ => {}
		}
		let half_y = (r.inverse() * Vec3::Y).abs().dot(s) * 0.5;
		if p.y + half_y < q.lowest_floor - 0.2 {
			continue;
		}
		// Ignore tiny trim and loose furnishings upstairs. Preserve long beams
		// regardless of their local axis and wide, thin floor panels.
		if p.y - half_y > 3. && s.max_element() < 0.8 && s.min_element() < 0.18 {
			continue;
		}
		let shape = match part.form {
			Form::Block | Form::Batter(_) if s.max_element() >= 0.32 && s.min_element() >= 0.06 => {
				Collider::cuboid(s.x, s.y, s.z)
			}
			Form::Frustum(1000) if s.x >= 0.08 && s.y >= 0.08 => Collider::cylinder(s.x, s.y),
			// Short flared pots are decorations. Their overhanging rims can
			// invalidate a standing capsule beside the planter at street level.
			Form::Frustum(top) if s.y >= 0.8 && s.x.max(s.x * top as f32 / 1000.) >= 0.10 => {
				// Keep the narrow end of tapered pillars clear of adjacent passages.
				let points = std::array::from_fn::<_, 24, _>(|i| {
					let (sin, cos) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
					let (y, radius) = if i < 12 { (-0.5, 1.) } else { (0.5, top as f32 / 1000.) };
					s * Vec3::new(radius * sin, y, radius * cos)
				});
				let Some(hull) = Collider::convex_hull(&points) else { continue };
				hull
			}
			_ => continue,
		};
		add(p, r, shape);
	}
	if !indices.is_empty() {
		commands.spawn((
			ChildOf(owner),
			Transform::IDENTITY,
			RigidBody::Static,
			PhysicsInteractionLayer::fixed_layers(),
			Collider::trimesh(vertices, indices),
		));
	}
	if !cells.is_empty() && std::env::var_os("MAYBRAID_QUARTER_ROUTE").is_some() {
		eprintln!(
			"COLLISION compounds={} shapes={}",
			cells.len(),
			cells.values().map(Vec::len).sum::<usize>()
		);
	}
	for parts in cells.into_values() {
		commands.spawn((
			ChildOf(owner),
			Transform::IDENTITY,
			RigidBody::Static,
			PhysicsInteractionLayer::fixed_layers(),
			Collider::compound(parts),
		));
	}
}

/// A site exists for the whole Richmond presentation region. Admit heavy pages
/// only near the viewer, retaining each site's material owners across floor swaps.
fn stream(
	mut commands: Commands,
	cameras: Query<(&Camera, &GlobalTransform, &Projection), With<Camera3d>>,
	mut sites: Query<(Entity, &richmond::DistrictSite, Option<&mut District>)>,
	entities: Query<()>,
	mut kit: Kit,
	mut skyline_material: Local<Option<Handle<StandardMaterial>>>,
) {
	kit.scene.pages.retain(|id, _| entities.contains(*id));
	if kit.scene.preview {
		return;
	}
	let Some((camera, transform, Projection::Perspective(projection))) = cameras
		.iter()
		.filter(|(camera, _, _)| camera.is_active)
		.max_by_key(|(camera, _, _)| camera.order)
	else {
		return;
	};
	let eye = transform.translation();
	let Some(size) = camera.physical_viewport_size().filter(|s| s.min_element() > 0) else {
		return;
	};
	let focal = size.y as f32 * 0.5 / (projection.fov * 0.5).tan();
	let tangent = size.as_vec2() / (2. * focal);
	kit.scene.camera = [
		eye.extend(focal),
		transform.right().extend(tangent.x),
		transform.up().extend(tangent.y),
		transform.forward().extend(0.),
	];
	let mut nearest = None;
	let mut best = f32::INFINITY;
	for (owner, site, existing) in &mut sites {
		let plan = &site.0;
		let at = site.transform();
		let local = at.rotation.inverse() * (eye - at.translation);
		let (distance, radius) = site.demand(eye);
		let reach = site.skyline_reach();
		let mut replace = None;
		if let Some(mut district) = existing {
			if distance > radius + 100. {
				district.retire(&mut commands, &mut kit);
				commands.entity(owner).remove::<District>();
				continue;
			}
			if !district.skyline {
				district.select_interiors(&mut commands, &mut kit, at, local);
				if let Some(root) = district.root {
					district.storeys.update(&mut commands, root, at, local, plan.seed);
				}
			}
			let Some(reach) = reach else { continue };
			if (district.skyline && distance >= reach)
				|| (!district.skyline && distance <= reach + 26.)
			{
				continue;
			}
			// A block stays visible until its replacement wins admission.
			replace = district.root;
		} else if distance >= radius {
			continue;
		}
		if distance < best {
			best = distance;
			nearest = Some((owner, site.clone(), at, local, replace));
		}
	}
	let Some((owner, site, at, local, replace)) = nearest else { return };
	if let Some(old) = replace {
		commands.entity(old).despawn();
		kit.scene.remove(old);
	}
	let _admit = bevy::log::tracing::info_span!("district_admit").entered();
	let plan = &site.0;
	if let Some(reach) = site.skyline_reach() {
		if best >= reach {
			let material = skyline_material.get_or_insert_with(|| {
				kit.smooth.add(StandardMaterial { perceptual_roughness: 0.96, ..default() })
			});
			let mesh = skyline::mesh(plan.kind.skyline(plan.seed).unwrap_or_default());
			let root = commands
				.spawn((
					ChildOf(owner),
					at,
					Mesh3d(kit.meshes.add(mesh)),
					MeshMaterial3d(material.clone()),
				))
				.id();
			commands.entity(owner).insert(District {
				root: Some(root),
				skyline: true,
				..default()
			});
			return;
		}
	}
	let mut q = site.generate();
	let mut district = District::default();
	let root = kit.place(&mut commands, at, &q, plan.kind, &mut district.palette);
	commands.entity(root).insert(ChildOf(owner));
	// The exterior bake inspects Hollow. Move the plans only after placing it.
	district.take_plans(&mut q);
	if std::env::var_os("MAYBRAID_DISTRICT_LOG").is_some() {
		if let richmond::SettlementCell::Connectivity(richmond::built::Connectivity::Footpaths(
			paths,
		)) = &site.1
		{
			for path in paths.iter() {
				eprintln!("FOOTPATH market={} points={path:?}", plan.seed);
			}
		}
		if let richmond::SettlementCell::Liminal(plots) = &site.1 {
			use urbanization_developments::quarters::MarketPlot;
			for plot in plots {
				if let MarketPlot::Outlying(lot) = plot {
					let p = at.transform_point(lot.at);
					eprintln!(
						"OUTLYING {:?} market={} seed={} x={} y={} z={} yaw={}",
						lot.kind,
						plan.seed,
						lot.seed,
						p.x,
						p.y,
						p.z,
						plan.yaw + lot.yaw
					);
				}
			}
		}
		eprintln!(
			"{} {:?} seed={} x={} y={} z={} parts={} gpu={} street={:?} courts={}",
			match site.1 {
				richmond::SettlementCell::Development => "DISTRICT",
				richmond::SettlementCell::Liminal(_) => "LIMINAL",
				richmond::SettlementCell::Connectivity(_) => "CONNECTIVITY",
			},
			plan.kind,
			plan.seed,
			at.translation.x,
			at.translation.y,
			at.translation.z,
			q.parts.len(),
			district.palette.catalog.enabled,
			q.public_walk,
			q.court_walks.len()
		);
	}
	if let Some(plan) = district.ports.as_deref() {
		port::cover(&mut commands, &mut kit, root, *plan);
	}
	planting::place(&mut commands, root, at, plan.kind, &q);
	district.storeys.add(root, &q);
	residents::populate(&mut commands, root, at, plan.kind, plan.seed, q);
	district.root = Some(root);
	district.select_interiors(&mut commands, &mut kit, at, local);
	district.storeys.update(&mut commands, root, at, local, plan.seed);
	commands.entity(owner).insert(district);
}
