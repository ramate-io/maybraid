use super::*;
use urbanization_developments::quarters::PalmSkin;

pub type Templates = HashMap<(Form, bool), Arc<Template>>;

pub struct Template {
	pub vertices: Vec<u8>,
	pub indices: Vec<u8>,
	lo: Vec3,
	hi: Vec3,
}
pub fn bytes(words: impl IntoIterator<Item = u32>) -> Vec<u8> {
	words.into_iter().flat_map(u32::to_le_bytes).collect()
}

impl Template {
	fn new(form: Form, coarse: bool) -> Self {
		let mesh = match (form, coarse) {
			(Form::RiverHouse, true) => pebble::mesh(true),
			(Form::Fold(skin), true) => fold_mesh(skin, true),
			(Form::Rain(skin), true) => rain_mesh(skin, true),
			(Form::Hull(skin), true) => port::hull(skin, true),
			(Form::Pod(skin), true) => pod_mesh(skin, true),
			(Form::Horn(skin), true) => earth::horn(skin, true),
			(Form::Ware(kind), true) => shells::ware(kind, 9),
			(Form::Batter(top), true) => {
				earth::batter_profile(top as f32 / 100., 12, &[(0., 1.), (1., 0.96)])
			}
			(Form::Frustum(top), true) => {
				ConicalFrustum { radius_top: top as f32 / 1000., radius_bottom: 1., height: 1. }
					.mesh()
					.resolution(8)
					.build()
			}
			(Form::Ellipsoid, true) => Sphere::new(1.).mesh().uv(8, 6),
			(Form::Ring(t), true) => {
				let r = t as f32 / 1000.;
				Torus::new(1. - r, 1. + r)
					.mesh()
					.major_resolution(16)
					.minor_resolution(5)
					.build()
			}
			(Form::Palm(skin), true) => palm::profile(skin, true),
			(Form::Crown, _) => palm::spray(),
			_ => shape(form),
		};
		let Some(VertexAttributeValues::Float32x3(points)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			unreachable!("district positions")
		};
		let Some(VertexAttributeValues::Float32x3(normals)) =
			mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
		else {
			unreachable!("district normals")
		};
		let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR);
		let mut lo = Vec3::splat(f32::INFINITY);
		let mut hi = -lo;
		let vertices = bytes(points.iter().enumerate().flat_map(|(i, p)| {
			lo = lo.min(Vec3::from_array(*p));
			hi = hi.max(Vec3::from_array(*p));
			let color = match colors {
				Some(VertexAttributeValues::Float32x4(c)) => c[i],
				_ => [1.; 4],
			};
			p.iter().copied().chain(normals[i]).chain(color).map(f32::to_bits)
		}));
		let indices = match mesh.indices() {
			Some(v) => bytes(v.iter().map(|i| i as u32)),
			None => bytes(0..points.len() as u32),
		};
		Self { vertices, indices, lo, hi }
	}
	pub(super) fn bounds(&self, p: &Instance) -> (Vec3, Vec3) {
		let c = p.center + p.rotation * ((self.lo + self.hi) * 0.5 * p.scale);
		let r = (self.hi - self.lo) * 0.5 * p.scale;
		let radius = (p.rotation * Vec3::X).abs() * r.x
			+ (p.rotation * Vec3::Y).abs() * r.y
			+ (p.rotation * Vec3::Z).abs() * r.z;
		(c - radius, c + radius)
	}
}

pub struct Batch {
	pub owner: Entity,
	pub envelope: bevy::camera::primitives::Aabb,
	pub form: (Form, bool),
	pub template: Arc<Template>,
	pub first: u32,
	pub capacity: u32,
	pub coarse: u32,
	// Union of eye positions from which any member can survive select.wesl.
	eye_min: Vec3,
	eye_max: Vec3,
}
impl Batch {
	pub fn in_range(&self, eye: Vec3) -> bool {
		eye.cmpge(self.eye_min).all() && eye.cmple(self.eye_max).all()
	}
	fn include(&mut self, bounds: [f32; 8]) {
		let center = Vec3::from_slice(&bounds[..3]);
		// Zero means structural. For finite reaches include the entire
		// detail group and the GPU's 25% hysteresis, even for shadow views.
		let reach = if bounds[3] > 0. { bounds[3] * 1.25 + 0.06 } else { f32::INFINITY };
		let r = Vec3::from_slice(&bounds[4..7]) + Vec3::splat(reach);
		self.eye_min = self.eye_min.min(center - r);
		self.eye_max = self.eye_max.max(center + r);
	}
}
#[derive(Default)]
pub struct Page {
	pub lamps: usize,
	pub parts: Vec<[u32; 12]>,
	pub bounds: Vec<[f32; 8]>,
	pub batches: Vec<Batch>,
}
const FACADE_REACH: f32 = 96.;

fn reach(layer: Detail) -> f32 {
	match layer {
		Detail::Structure => 0.,
		Detail::Facade => FACADE_REACH,
		Detail::Hall | Detail::Circulation => 24.,
		Detail::Workroom => 16.,
		Detail::Fittings => 12.,
		Detail::Tools => 8.,
	}
}
// Keep broad fabric, deck plates, window cores and cut faces. A slender
// railing should not be classified as a slab on the strength of its length.
fn exterior(p: &Instance) -> f32 {
	match p.form {
		Form::RiverHouse | Form::SunVane(_) => 0.,
		Form::Shard if p.scale.x > 0.4 || p.scale.y > 9. => 0.,
		Form::Palm(PalmSkin::Rail | PalmSkin::Shutter) => FACADE_REACH,
		Form::Rain(_)
		| Form::Hull(_)
		| Form::Pod(_)
		| Form::Horn(_)
		| Form::Fold(_)
		| Form::Awning
		| Form::Arcade(_)
		| Form::Palm(_)
		| Form::Sail(_) => 0.,
		Form::Crown => 42.,
		_ => {
			let mut axes = p.scale.to_array();
			axes.sort_unstable_by(f32::total_cmp);
			if axes[1] >= 1.5 || axes[2] >= 9. && axes[1] >= 0.35 {
				0.
			} else if axes[1] >= 0.3 || axes[2] >= 3. {
				FACADE_REACH
			} else {
				42.
			}
		}
	}
}
impl Page {
	// A single view selects all districts. Convert the shared local bounds
	// once when admitting a page, including the district's yaw.
	pub fn to_world_bounds(&mut self, site: Transform) {
		let rotation = Mat3::from_quat(site.rotation).abs();
		for bounds in &mut self.bounds {
			let center = site.transform_point(Vec3::from_slice(&bounds[..3]));
			let extent = rotation * Vec3::from_slice(&bounds[4..7]);
			bounds[..3].copy_from_slice(&center.to_array());
			bounds[4..7].copy_from_slice(&extent.to_array());
		}
		for part in &self.parts {
			let batch = &mut self.batches[part[3] as usize];
			let bounds = self.bounds[part[7] as usize];
			batch.include(bounds);
			let coarse = batch.coarse;
			if coarse != part[3] {
				self.batches[coarse as usize].include(bounds);
			}
		}
	}

	pub fn new(
		q: &Quarter,
		templates: &mut Templates,
		site: Transform,
		mut owner: impl FnMut(&Instance) -> Entity,
	) -> Self {
		let mut page = Self { lamps: q.lamps.len(), ..Self::default() };
		let mut membership = vec![None; q.parts.len()];
		for (id, range) in q.details.iter().enumerate() {
			membership[range.parts.clone()].fill(Some(id));
		}
		let mut groups =
			vec![(Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)); q.details.len()];
		let mut batches = HashMap::new();
		for (i, p) in q.parts.iter().enumerate() {
			let key = (owner(p), p.form);
			let batch = *batches.entry(key).or_insert_with(|| {
				let first = page.batches.len() as u32;
				let simplify = matches!(
					p.form,
					Form::RiverHouse
						| Form::Rain(_) | Form::Hull(_)
						| Form::Pod(_) | Form::Horn(_)
						| Form::Fold(_) | Form::Ware(_)
						| Form::Ring(_) | Form::Ellipsoid
						| Form::Frustum(_) | Form::Batter(_)
						| Form::Palm(
							PalmSkin::Lancet
								| PalmSkin::Port | PalmSkin::Keel
								| PalmSkin::Eye | PalmSkin::Rail
								| PalmSkin::Landing | PalmSkin::Parapet
								| PalmSkin::Shutter
						)
				);
				for coarse in [false, true].into_iter().take(1 + usize::from(simplify)) {
					let form = (p.form, coarse);
					let template = templates
						.entry(form)
						.or_insert_with(|| Arc::new(Template::new(p.form, coarse)))
						.clone();
					page.batches.push(Batch {
						owner: key.0,
						envelope: default(),
						form,
						template,
						first: 0,
						capacity: 0,
						coarse: first + u32::from(simplify),
						eye_min: Vec3::splat(f32::INFINITY),
						eye_max: Vec3::splat(f32::NEG_INFINITY),
					});
				}
				first
			});
			let index = batch as usize;
			let coarse = page.batches[index].coarse as usize;
			let (mut lo, mut hi) = page.batches[index].template.bounds(p);
			if coarse != index {
				let (l, h) = page.batches[coarse].template.bounds(p);
				lo = lo.min(l);
				hi = hi.max(h);
			}
			// A conservative world-space envelope for rejecting entire indirect
			// commands in side views and individual shadow cascades.
			let b = &mut page.batches[index];
			let pad = Vec3::splat(0.06);
			// Selection uses the local camera. Draw bounds and the instance
			// transform must include the site's yaw in world space.
			let center = site.transform_point((lo + hi) * 0.5);
			let radius = Mat3::from_quat(site.rotation).abs() * ((hi - lo) * 0.5);
			let mut min = center - radius - pad;
			let mut max = center + radius + pad;
			if b.capacity > 0 {
				min = min.min((b.envelope.center - b.envelope.half_extents).into());
				max = max.max((b.envelope.center + b.envelope.half_extents).into());
			}
			b.envelope = bevy::camera::primitives::Aabb::from_min_max(min, max);
			b.capacity += 1;
			page.batches[coarse].envelope = page.batches[index].envelope;
			if let Some(id) = membership[i] {
				let group = &mut groups[id];
				group.0 = group.0.min(lo);
				group.1 = group.1.max(hi);
			}
			let [x, y, z] = site.transform_point(p.center).to_array().map(f32::to_bits);
			let [a, b, c] = p.scale.to_array().map(f32::to_bits);
			let [u, v, w, r] = (site.rotation * p.rotation).to_array().map(f32::to_bits);
			let id = page.bounds.len() as u32;
			let center = (lo + hi) * 0.5;
			let extent = (hi - lo) * 0.5;
			let distance = membership[i].map_or_else(|| exterior(p), |j| reach(q.details[j].layer));
			// The three skins share the same decision at the rolled rim.
			let error = if matches!(p.form, Form::Horn(_)) {
				0.091
			} else {
				extent.max_element()
					* match p.form {
						Form::Palm(PalmSkin::Keel) => 0.004,
						Form::Palm(PalmSkin::Port | PalmSkin::Lancet) => 0.03,
						Form::Palm(_)
						| Form::Rain(_)
						| Form::Fold(_)
						| Form::Hull(_)
						| Form::Pod(_) => 0.011,
						Form::Ring(_) => 0.025,
						Form::Batter(_) => 0.08,
						_ => 0.09,
					}
			};
			page.bounds.push([
				center.x, center.y, center.z, distance, extent.x, extent.y, extent.z, error,
			]);
			page.parts.push([x, y, z, batch, a, b, c, id, u, v, w, r]);
		}
		// Share one visibility box per room assembly. Keep independent curve
		// errors for the handful of forms with a lower resolution template.
		let mut shared = HashMap::new();
		let original = std::mem::take(&mut page.bounds);
		for (i, record) in page.parts.iter_mut().enumerate() {
			let batch = &page.batches[record[3] as usize];
			let mut bounds = original[i];
			if let Some(id) = membership[i] {
				let (lo, hi) = groups[id];
				bounds[..3].copy_from_slice(&((lo + hi) * 0.5).to_array());
				bounds[4..7].copy_from_slice(&((hi - lo) * 0.5).to_array());
				if batch.coarse == record[3] {
					record[7] = *shared.entry(id).or_insert_with(|| {
						page.bounds.push(bounds);
						page.bounds.len() as u32 - 1
					});
					continue;
				}
			}
			record[7] = page.bounds.len() as u32;
			page.bounds.push(bounds);
		}
		let mut first = 0;
		let mut count = 0;
		for b in &mut page.batches {
			if !b.form.1 {
				count = b.capacity;
			}
			b.capacity = count;
			b.first = first;
			first += count;
		}
		page
	}
}
