//! OUT 73 hollow probes a dry hillside, hollow-bank probes the Discovery river.
//! --walk-hollow and --walk-bank inspect these sites. hollow-bridges keeps the first market.
//! OUT 73 --walk-suns explores the sanctuary. --suns=domes or --suns=vanes fixes its skyline.
//! OUT 73 --walk-chime starts inside Dusk Chime. --legacy-chime keeps the earlier shops.
//! OUT 73 --chime-seeds=73,0,2,1 eaves captures several Dusk Chime layouts.
//! OUT 17 ridge, --walk-ridge or legacy-ridge selects East Ridge.
//! OUT 73 souk or confluence captures the mixed hillside. --walk-confluence walks it.
//! OUT 73 legacy keeps the earlier static shops.
//! Photograph generated districts on a streamed Discovery site.
//! cargo run -p maybraid-world-playground --example quarters -- OUT [seed] [--disk-gate|--gallery-gate] [--inlaid] [--ochre-vault|--marble-vault] [view ...]
//! OUT 73 --walk-overhang visits the cantilever district. Use --overhang-seeds=73,1,2
//! for a series of stills. OUT 73 hall iron-hall captures Overhang and Iron Hall
//! together. OUT 73 --iron-hall retains the original market camera names.
//! Use OUT 73 --eclipse-seeds=73,0,114,4,6 VIEW ... to capture matched sites.
//! Use --ring-style=arcade or --ring-style=suspended to override the seeded market.
//! Use OUT 73 --walk-ring for Ring Hall. F visits the top level. L, T and N visit
//! the display or stalls, public stair and ground floor. R returns to the entrance.
//! Use OUT 73 --ring-seeds=73,0,114 VIEW ... for repeated Ring Hall captures.
//! Use OUT 73 --walk-eclipse for the globe. F visits the gallery, R returns to the bridge.
//! L starts below the bridge, T at the spire stair and N inside the nave.
//! Use OUT 73 --walk-wing for Meridian. WASD moves, arrows look, Tab switches sides,
//! F visits the upper hall, R returns to the crossing and Escape exits.
#[path = "quarters/arcade.rs"]
mod arcade;
#[path = "quarters/benchmark.rs"]
mod benchmark;
#[path = "quarters/district.rs"]
mod district;
#[path = "quarters/earth.rs"]
mod earth;
#[path = "quarters/giwa.rs"]
mod giwa;
#[path = "quarters/lod.rs"]
mod lod;
#[path = "quarters/palm.rs"]
mod palm;
#[path = "quarters/pebble.rs"]
mod pebble;
#[path = "quarters/planting.rs"]
mod planting;
#[path = "quarters/port.rs"]
mod port;
#[path = "quarters/shells.rs"]
mod shells;
#[path = "quarters/survey.rs"]
mod survey;
#[path = "quarters/traversal.rs"]
mod traversal;
#[path = "quarters/vane.rs"]
mod vane;
#[path = "quarters/walk.rs"]
mod walk;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot},
};
use building_shaders::{
	UrbanSurfaceMaterial, RECIPE_FABRIC, RECIPE_IRON, RECIPE_STONE, RECIPE_STUCCO,
	RECIPE_TERRACOTTA, RECIPE_WOOD,
};
use durham::{CascadeChunk, DurhamSurface};
use material_ref::MaterialRef;
use maybraid_gameplay::GameplayPlugin;
use maybraid_sky::{ShadowQuality, SkyClock};
use maybraid_world::{player_spawn_xz, WorldPlugin};
use std::{
	collections::{HashMap, VecDeque},
	path::{Path, PathBuf},
	time::Duration,
};
use urbanization_developments::quarters::{
	CourtPlan, CourtRoom, EclipseHall, EclipsePlan, EclipseRoom, ExchangeGate, ExchangePaving,
	ExchangePlan, Finish, FoldPlan, FoldRoom, Form, HollowPlan, HollowRoom, Instance,
	MarketTradition, MeridianPlan, MeridianVault, OrraPlan, OrraRoom, OverhangPlan, PodSkin,
	PortRoom, Quarter, QuarterKind, RainSkin, RingPlan, RingRoom, RingStyle, ShopFloor, VesperPlan,
	VesperRoom, View, WeirFloor, WeirPlan, Wing,
};
use world_player::PlaygroundMode;

#[derive(Resource)]
struct Study {
	bench: Option<benchmark::Run>,
	controller: bool,
	annex: bool,
	audit: bool,
	dwell_secs: Option<f64>,
	still_frames: u32,
	walk: Option<walk::Walk>,
	walk_market: bool,
	site: Transform,
	output: PathBuf,
	series: bool,
	queue: VecDeque<(QuarterKind, Quarter)>,
	phase: f32,
	hillside: Option<(u32, Vec<String>, MarketTradition)>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let mut args = std::env::args().skip(1);
	let output = PathBuf::from(args.next().ok_or("expected output directory")?);
	std::fs::create_dir_all(&output)?;
	let seed = args.next().map(|v| v.parse()).transpose()?.unwrap_or(73);
	let mut selected: Vec<_> = args.collect();
	let bench = benchmark::Run::parse(&selected, seed)?;
	if bench.is_some() {
		selected.clear();
	}
	let mut hall = None;
	use urbanization_developments::quarters::SunCrown;
	let mut crown = None;
	for opt in selected.iter().filter_map(|a| a.strip_prefix("--suns=")) {
		crown = Some(match opt {
			"domes" => SunCrown::Domes,
			"vanes" => SunCrown::Vanes,
			_ => return Err("use --suns=domes or --suns=vanes".into()),
		});
	}
	selected.retain(|a| !a.starts_with("--suns="));
	let mut series = Vec::new();
	let mut series_kind = QuarterKind::Eclipse;
	let iron = selected.iter().any(|arg| arg == "--iron-hall");
	let mut ring_style = None;
	for option in &selected {
		if let Some(names) = option
			.strip_prefix("--ring-seeds=")
			.or_else(|| option.strip_prefix("--chime-seeds="))
			.or_else(|| option.strip_prefix("--overhang-seeds="))
			.or_else(|| option.strip_prefix("--eclipse-seeds="))
		{
			if !series.is_empty() {
				return Err("choose one seed series".into());
			}
			series_kind = if option.starts_with("--chime-seeds=") {
				QuarterKind::OldCity
			} else if option.starts_with("--ring-seeds=") {
				QuarterKind::Halles
			} else if option.starts_with("--overhang-seeds=") {
				QuarterKind::Bourse
			} else {
				QuarterKind::Eclipse
			};
			series = names.split(',').map(str::parse::<u32>).collect::<Result<_, _>>()?;
		}
		if let Some(name) = option.strip_prefix("--ring-style=") {
			ring_style = Some(match name {
				"arcade" => RingStyle::Arcade,
				"suspended" => RingStyle::Suspended,
				_ => return Err("expected --ring-style=arcade or --ring-style=suspended".into()),
			});
		}
		if let Some(name) = option.strip_prefix("--eclipse-hall=") {
			hall = Some(match name {
				"sanctum" => EclipseHall::Sanctum,
				"repository" => EclipseHall::Repository,
				"garden" => EclipseHall::Garden,
				"assembly" => EclipseHall::Assembly,
				"reliquary" => EclipseHall::Reliquary,
				_ => return Err("unknown eclipse hall".into()),
			});
		}
	}
	selected.retain(|a| {
		a != "--iron-hall"
			&& !a.starts_with("--overhang-seeds=")
			&& !a.starts_with("--ring-style=")
			&& !a.starts_with("--ring-seeds=")
			&& !a.starts_with("--chime-seeds=")
			&& !a.starts_with("--eclipse-seeds=")
			&& !a.starts_with("--eclipse-hall=")
	});
	let old_chime = selected.iter().any(|arg| arg == "--legacy-chime");
	selected.retain(|arg| arg != "--legacy-chime");
	let walking = if selected.iter().any(|s| s == "--walk-suns") {
		selected = vec!["sun-gate".into()];
		Some(QuarterKind::Sanctuary)
	} else if selected.iter().any(|s| s == "--walk-chime") {
		selected = vec!["hollow-shop".into()];
		Some(QuarterKind::OldCity)
	} else if selected.iter().any(|s| s == "--walk-overhang") {
		selected = vec!["overhang-lane".into()];
		Some(QuarterKind::Bourse)
	} else if selected.iter().any(|s| s == "--walk-ring") {
		selected = vec!["ring-entry".into()];
		Some(QuarterKind::Halles)
	} else if selected.iter().any(|s| s == "--walk-eclipse") {
		selected = vec!["eclipse-bridge".into()];
		Some(QuarterKind::Eclipse)
	} else if selected.iter().any(|s| s == "--walk-wing") {
		selected = vec!["--marble-vault".into(), "meridian-stair".into()];
		Some(QuarterKind::Meridian)
	} else {
		None
	};
	let mut walk = None;
	let mut gate = ExchangeGate::default();
	let mut vault = MeridianVault::Long;
	let mut road = ExchangePaving::Flagstone;
	selected.retain(|arg| {
		match arg.as_str() {
			"--disk-gate" => gate = ExchangeGate::Round,
			"--gallery-gate" => gate = ExchangeGate::Gallery,
			"--marble-vault" => vault = MeridianVault::Marble,
			"--ochre-vault" => vault = MeridianVault::Ochre,
			"--inlaid" => road = ExchangePaving::Inlaid,
			_ => return true,
		}
		false
	});
	let bank = selected
		.first()
		.is_some_and(|arg| matches!(arg.as_str(), "hollow-bank" | "--walk-bank"));
	let waterfront = selected.first().is_some_and(|arg| arg == "hollow-water");
	let earlier = selected.first().is_some_and(|arg| arg == "hollow-bridges");
	let walk_hollow = selected
		.first()
		.is_some_and(|arg| matches!(arg.as_str(), "--walk-hollow" | "--walk-bank"));
	let walk_mixed = selected.first().is_some_and(|arg| arg == "--walk-confluence");
	let legacy = selected.first().is_some_and(|arg| arg == "legacy");
	let bridges = waterfront
		|| bank
		|| earlier
		|| walk_hollow
		|| selected.first().is_some_and(|arg| arg == "hollow");
	let walk_ridge = selected.first().is_some_and(|arg| arg == "--walk-ridge");
	let old_ridge = selected.first().is_some_and(|arg| arg == "legacy-ridge");
	let ridge = walk_ridge || old_ridge || selected.first().is_some_and(|arg| arg == "ridge");
	let hillside = ridge
		|| bridges
		|| legacy
		|| walk_mixed
		|| selected
			.first()
			.is_some_and(|arg| matches!(arg.as_str(), "souk" | "confluence"));
	if hillside {
		selected.remove(0);
	}
	if !series.is_empty() && (hillside || walking.is_some()) {
		return Err("A seed series requires still cameras".into());
	}
	if old_chime
		&& (iron
			|| hillside
			|| walking.is_some()
			|| !series.is_empty()
			|| hall.is_some()
			|| ring_style.is_some())
	{
		return Err("--legacy-chime requires a single still site".into());
	}
	if iron
		&& (hillside
			|| walking.is_some()
			|| !series.is_empty()
			|| hall.is_some()
			|| ring_style.is_some())
	{
		return Err("--iron-hall requires a single still site".into());
	}
	if hall.is_some()
		&& (series_kind == QuarterKind::Bourse || walking == Some(QuarterKind::Bourse))
	{
		return Err("an Eclipse hall cannot be used with Overhang".into());
	}
	if ring_style.is_some()
		&& (hall.is_some()
			|| (!series.is_empty() && series_kind != QuarterKind::Halles)
			|| hillside
			|| walking.is_some_and(|kind| kind != QuarterKind::Halles))
	{
		return Err("a Ring Hall style requires a Ring Hall preview".into());
	}
	let ring = |n| {
		Quarter::ring(match ring_style {
			Some(style) => RingPlan::with_style(n, style),
			None => RingPlan::new(n),
		})
	};
	let route = std::env::var("MAYBRAID_QUARTER_ROUTE").ok();
	if let Some(name) = route.as_deref() {
		if !matches!(name, "sun-cross" | "lane" | "iron-nave" | "palm-stop" | "sun-gate")
			|| selected.as_slice() != [name]
			|| bench.is_some()
		{
			return Err("supply only the requested street view for a controller walk".into());
		}
	}
	let mut queue = VecDeque::new();
	let eclipse = |n| {
		let mut recipe = EclipsePlan::new(n);
		if let Some(h) = hall {
			recipe.hall = h;
		}
		Quarter::eclipse(recipe)
	};
	for &n in &series {
		let kind = series_kind;
		let mut q = match kind {
			QuarterKind::Halles => ring(n),
			QuarterKind::Eclipse => eclipse(n),
			_ => Quarter::generate(kind, n),
		};
		q.views
			.retain(|v| selected.is_empty() || selected.iter().any(|arg| arg == v.name));
		q.views.sort_by_key(|v| selected.iter().position(|arg| arg == v.name));
		if !q.views.is_empty() {
			queue.push_back((kind, q));
		}
	}

	for kind in QuarterKind::ALL {
		if hillside || !series.is_empty() {
			break;
		}
		if (bench.is_some() && !benchmark::Run::includes(kind))
			|| (crown.is_some() && kind != QuarterKind::Sanctuary)
			|| (old_chime && kind != QuarterKind::OldCity)
			|| (iron && kind != QuarterKind::IronHall)
			|| (hall.is_some() && kind != QuarterKind::Eclipse)
			|| (ring_style.is_some() && kind != QuarterKind::Halles)
		{
			continue;
		}
		let mut q = if let Some(style) = crown {
			Quarter::two_suns(seed, style)
		} else if old_chime {
			Quarter::legacy_chime(seed)
		} else if iron {
			Quarter::iron_hall(seed)
		} else if kind == QuarterKind::Halles {
			ring(seed)
		} else if kind == QuarterKind::Eclipse {
			eclipse(seed)
		} else if kind == QuarterKind::Exchange {
			Quarter::exchange_with_gate(seed, road, gate)
		} else if kind == QuarterKind::Meridian {
			Quarter::meridian(seed, vault)
		} else {
			Quarter::generate(kind, seed)
		};
		if bench.is_some() {
			benchmark::Run::prepare(kind, &mut q)?;
		}
		if walking == Some(kind) {
			walk = Some(walk::Walk::new(&q));
		}
		q.views.retain(|v| selected.is_empty() || selected.iter().any(|n| n == v.name));
		if !selected.is_empty() {
			q.views.sort_by_key(|v| selected.iter().position(|n| n == v.name));
		}
		if !q.views.is_empty() {
			if kind == QuarterKind::Sanctuary
				&& std::env::var_os("MAYBRAID_QUARTER_ANNEX").is_some()
			{
				if !q.views.iter().any(|v| v.name == "sun-gate") {
					return Err("annex needs sun-gate".into());
				}
				traversal::annex(&mut q, seed);
			}
			queue.push_back((kind, q));
		}
	}
	if std::env::var_os("MAYBRAID_SUNS_FIRST").is_some() {
		queue.make_contiguous().sort_by_key(|(kind, _)| *kind != QuarterKind::Sanctuary);
	}
	if route.is_some() && queue.len() != 1 {
		return Err("controller requires a single district".into());
	}
	if queue.is_empty() && !hillside {
		return Err("no matching views".into());
	}
	let (x, z) = if bank {
		(21706.086, 20760.62)
	} else if ridge {
		(21714., 20780.)
	} else if hillside {
		(21678., 20780.)
	} else {
		(21642., 20784.)
	};
	let phase = std::env::var("MAYBRAID_SKY_PHASE")
		.ok()
		.as_deref()
		.and_then(SkyClock::parse_phase)
		.unwrap_or(0.39);
	let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
	let exit = App::new()
		.insert_resource(Study {
			bench,
			controller: route.is_some(),
			annex: std::env::var_os("MAYBRAID_QUARTER_ANNEX").is_some(),
			audit: std::env::var_os("MAYBRAID_QUARTER_AUDIT").is_some(),
			dwell_secs: std::env::var("MAYBRAID_POSE_SECONDS")
				.ok()
				.map(|s| s.parse::<f64>())
				.transpose()?
				.filter(|n| n.is_finite() && *n > 0.),
			still_frames: std::env::var("MAYBRAID_STILL_FRAMES")
				.ok()
				.map(|s| s.parse::<u32>())
				.transpose()?
				.unwrap_or(6)
				.clamp(3, 900),
			walk,
			walk_market: walk_hollow || walk_mixed || walk_ridge,
			site: Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(if bank {
				2.7488935
			} else {
				0.
			})),
			output,
			series: !series.is_empty(),
			queue,
			phase,
			hillside: hillside.then_some((
				seed,
				selected,
				if old_ridge {
					MarketTradition::LegacyRidge
				} else if ridge {
					MarketTradition::Ridge
				} else if legacy {
					MarketTradition::Legacy
				} else if waterfront {
					MarketTradition::Waterfront
				} else if earlier {
					MarketTradition::Bridges
				} else if bridges {
					MarketTradition::Hollow
				} else {
					MarketTradition::Confluence
				},
			)),
		})
		.insert_resource(chico::hcsg::ForestClearings(vec![if hillside {
			Rect::from_center_size(
				Vec2::new(x, z),
				Vec2::splat(if bridges && !earlier { 156. } else { 100. }),
			)
		} else {
			Rect::new(21522., 20676., 21768., 20902.)
		}]))
		.insert_resource(player_spawn_xz(Some(Vec2::new(x, z))))
		.insert_resource(ShadowQuality::Low)
		.add_plugins(
			DefaultPlugins
				.set(bevy::render::RenderPlugin {
					synchronous_pipeline_compilation: true,
					..default()
				})
				.set(WindowPlugin {
					primary_window: Some(Window {
						resolution: (1280, 800).into(),
						present_mode: maybraid_world::default_window_present_mode(),
						mode: if std::env::var("MAYBRAID_FULLSCREEN").as_deref() == Ok("1") {
							bevy::window::WindowMode::BorderlessFullscreen(
								if std::env::var_os("MAYBRAID_PRIMARY_MONITOR").is_some() {
									bevy::window::MonitorSelection::Primary
								} else {
									bevy::window::MonitorSelection::Current
								},
							)
						} else {
							bevy::window::WindowMode::Windowed
						},
						..default()
					}),
					..default()
				})
				.set(AssetPlugin { file_path: assets.to_string_lossy().into(), ..default() }),
		)
		.add_plugins(WorldPlugin::game())
		.add_plugins(GameplayPlugin)
		.add_plugins(lod::DistrictPlugin)
		.insert_resource(PlaygroundMode::Free)
		.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
			1. / 60.,
		)))
		.add_systems(Startup, traversal::start_simulation)
		.add_systems(
			PostUpdate,
			traversal::prime_view
				.after(compose)
				.before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
		)
		.add_systems(Update, traversal::drive.in_set(player::MotorRequestStage::Standard))
		.add_systems(PostUpdate, compose.before(TransformSystems::Propagate))
		.add_systems(Update, |mut nodes: Query<&mut Node, Added<Node>>| {
			for mut node in &mut nodes {
				node.display = Display::None;
			}
		})
		.run();
	if !exit.is_success() {
		return Err("district run did not complete".into());
	}
	Ok(())
}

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
fn smooth_material(p: &Instance, (metal, rough, coat): (f32, f32, f32)) -> StandardMaterial {
	let kind = p.finish_kind();
	let base = rgb(p.finish);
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
struct Kit<'w> {
	patch_smooth: ResMut<'w, Assets<lod::Smooth>>,
	patch_surfaces: ResMut<'w, Assets<lod::Surface>>,
	scene: ResMut<'w, lod::Scene>,
	adapter: Res<'w, bevy::render::renderer::RenderAdapter>,
	device: Res<'w, bevy::render::renderer::RenderDevice>,
	images: ResMut<'w, Assets<Image>>,
	meshes: ResMut<'w, Assets<Mesh>>,
	surfaces: ResMut<'w, Assets<UrbanSurfaceMaterial>>,
	smooth: ResMut<'w, Assets<StandardMaterial>>,
}
// The district and all its active storeys share the same asset handles.
#[derive(Default)]
struct Palette {
	catalog: lod::Catalog,
	field: Option<Handle<Image>>,
	meshes: HashMap<Form, Handle<Mesh>>,
	surfaces: HashMap<(u32, bool), Handle<UrbanSurfaceMaterial>>,
	polished: HashMap<u32, Handle<StandardMaterial>>,
}

impl Kit<'_> {
	fn place(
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
		*self.scene = lod::Scene { root: palette.catalog.enabled.then_some(root), ..default() };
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
		if std::env::var_os("MAYBRAID_QUARTER_ROUTE").is_some() {
			traversal::collision(commands, q, root);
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
						self.smooth.add(smooth_material(p, (metal, rough, coat)))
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
enum Address {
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
}

#[derive(Default)]
struct Capture {
	frame: u32,
	drawn: u32,
	dwell: Option<std::time::Instant>,
	root: Option<Entity>,
	views: VecDeque<View>,
	palette: Palette,
	weir: Option<Box<WeirPlan>>,
	last_eye: Option<Vec3>,
	court: Option<Box<CourtPlan>>,
	exchange: Option<Box<ExchangePlan>>,
	fold: Option<Box<FoldPlan>>,
	orra: Option<Box<OrraPlan>>,
	vesper: Option<Box<VesperPlan>>,
	ports: Option<Box<MeridianPlan>>,
	eclipse: Option<EclipsePlan>,
	ring: Option<RingPlan>,
	overhang: Option<OverhangPlan>,
	hollow: Option<HollowPlan>,
	floors: HashMap<Address, Entity>,
}

impl Capture {
	fn select_interiors(
		&mut self,
		commands: &mut Commands,
		kit: &mut Kit,
		site: Transform,
		eye: Vec3,
	) {
		let Some(root) = self.root else {
			return;
		};
		let selected: Vec<Address> = if let Some(plan) = self.weir.as_ref() {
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
		self.floors.retain(|id, entity| {
			if selected.contains(id) {
				return true;
			}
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
			slot.insert(floor);
		}
	}
}

fn compose(
	mut commands: Commands,
	mut cameras: Query<(&mut Transform, &mut Camera, &mut Projection), With<Camera3d>>,
	ground: DurhamSurface,
	mut clock: ResMut<SkyClock>,
	tiles: Query<Has<Mesh3d>, With<CascadeChunk>>,
	mut study: ResMut<Study>,
	keys: Res<ButtonInput<KeyCode>>,
	time: Res<Time<Real>>,
	mut capture: Local<Capture>,
	mut route: Option<ResMut<traversal::Route>>,
	mut pad_index: Local<usize>,
	windows: Query<&Window>,
	mut kit: Kit,
	mut exit: MessageWriter<AppExit>,
) {
	let Ok((mut t, mut camera, mut proj)) = cameras.single_mut() else {
		return;
	};
	capture.frame += 1;
	if study.walk.is_some() && keys.just_pressed(KeyCode::Escape) {
		exit.write(AppExit::Success);
		return;
	}
	if route.is_none()
		&& capture.frame > 1000
		&& (capture.root.is_none()
			|| (study.walk.is_none() && (study.bench.is_none() || capture.views.is_empty())))
	{
		exit.write(AppExit::error());
		return;
	}
	clock.phase = study.phase;
	clock.paused = true;
	let ready = tiles.iter().filter(|v| *v).count();
	let center = study.site.translation.xz();
	if capture.root.is_none() {
		camera.is_active = false;
		let height = ground.composed_height_at(center);
		if capture.frame % 40 == 1 {
			eprintln!("{} {ready} tiles {height:?}", capture.frame);
		}

		study.site.translation.y = height.unwrap_or(-400.) + 1.;
		*t = study.site * Transform::from_xyz(35., 35., 55.).looking_at(Vec3::ZERO, Vec3::Y);
		if capture.frame < 126 || ready < 105 || height.is_none() {
			return;
		}
	}
	if let Some((seed, selected, tradition)) = &study.hillside {
		let site = Transform { translation: study.site.translation - Vec3::Y, ..study.site };
		let mut survey =
			survey::Survey { surface: &ground, origin: site.translation, rotation: site.rotation };
		let Some(dry) = survey.dry() else {
			return;
		};
		let Some((mut q, plan)) =
			dry.then(|| Quarter::hillside_with(&mut survey, *seed, *tradition)).flatten()
		else {
			eprintln!("Failed to fit hillside seed {seed} (dry={dry})");
			exit.write(AppExit::error());
			return;
		};
		if let Some(w) = &q.waterfront {
			eprintln!("River Hollow {w:?}");
		}
		if !study.walk_market {
			q.views.retain(|v| selected.is_empty() || selected.iter().any(|n| n == v.name));
		}
		if q.views.is_empty() {
			eprintln!("No matching hillside views");
			exit.write(AppExit::error());
			return;
		}
		eprintln!(
			"Hillside seed {seed} at {site:?}, {} parts, {} trees, {} saplings",
			q.parts.len(),
			q.trees.len(),
			q.saplings.len()
		);
		let (lo, hi) = plan.nodes.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), n| {
			(lo.min(n.elevation), hi.max(n.elevation))
		});
		eprintln!(
			"{} shops, {} junctions, {} links, {:.2} m rise",
			plan.stall_count(),
			plan.nodes.len(),
			plan.edges.len(),
			hi - lo
		);
		if let Some(hollow) = &q.hollow {
			let (yards, bridges, alleys) = hollow.connections();
			eprintln!("Shop counts by number of lofts: {:?}", hollow.storeys());
			eprintln!("{yards} rear courts, {bridges} upper crossings, {alleys} back lanes");
		}
		if study.walk_market {
			study.walk = Some(walk::Walk::new(&q));
		}
		let root = kit.place(&mut commands, site, &q, QuarterKind::OldCity, &mut capture.palette);
		capture.hollow = q.hollow.take();
		planting::place(&mut commands, root, site, QuarterKind::OldCity, &q);
		study.site = site;
		study.hillside = None;
		capture.root = Some(root);
		capture.views = q.views.into();
	} else if capture.views.is_empty() {
		let Some((kind, mut q)) = study.queue.pop_front() else {
			if let Some(run) = &study.bench {
				if let Err(e) = run.finish(&study.output) {
					eprintln!("{e}");
					exit.write(AppExit::error());
					return;
				}
			}
			exit.write(AppExit::Success);
			return;
		};

		// Surveyed sites in the same valley. Wait for all terrain
		// samples before accepting a pad. Use the high side as street datum
		// and extend the masonry footings into the downhill bank.
		let (x, z, yaw) = match kind {
			// The long arch reaches the river at the short vault's position.
			QuarterKind::Meridian if q.ports.as_ref().is_some_and(|p| p.is_long()) => {
				(21648., 20792., 1.35)
			}
			QuarterKind::OldCity => (21618., 20762., -2.41),
			QuarterKind::Exchange => (21618., 20762., 0.73),
			QuarterKind::Choir
			| QuarterKind::Meridian
			| QuarterKind::Eclipse
			| QuarterKind::Sanctuary => (21660., 20780., 1.14),
			QuarterKind::Bourse
			| QuarterKind::IronHall
			| QuarterKind::Halles
			| QuarterKind::Fold
			| QuarterKind::Raincourt => (21636., 20792., -std::f32::consts::FRAC_PI_2),
			QuarterKind::PalmCourt | QuarterKind::LoomGate | QuarterKind::BlackWeir => {
				(21636., 20792., 0.)
			}
		};
		// Centre the two pads in the reserved clearing for the adjacency probe.
		let (x, z, yaw) = if kind == QuarterKind::Sanctuary && study.annex {
			// Fit both complete pads on dry land. Try the north-south pair, then
			// follow the long axis of the valley if the gate would meet a river.
			let Some(pose) = traversal::PADS.get(*pad_index) else {
				eprintln!("No dry adjacent site");
				exit.write(AppExit::error());
				return;
			};
			*pose
		} else {
			(x, z, yaw)
		};
		let mut site = Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(yaw));
		let half = if q.ports.as_ref().is_some_and(|p| !p.is_long()) {
			Vec2::splat(66.)
		} else {
			kind.foundation()
		};
		let mut high = f32::NEG_INFINITY;
		let mut low = f32::INFINITY;
		let mut pads = vec![(Vec3::ZERO, half)];
		if kind == QuarterKind::Sanctuary && study.annex {
			pads.push((traversal::annex_offset(&q), QuarterKind::IronHall.foundation()));
		}
		for (offset, half) in pads {
			for row in -16..=16 {
				for col in -16..=16 {
					let p = site
						.transform_point(
							offset
								+ Vec3::new(
									half.x * col as f32 / 16.,
									0.,
									half.y * row as f32 / 16.,
								),
						)
						.xz();
					let (Some(y), Ok(water)) =
						(ground.composed_height_at(p), ground.water_column_at(p))
					else {
						study.queue.push_front((kind, q));
						return;
					};
					if water.is_some() {
						eprintln!("Wet site {kind:?} at {p:?}");
						if kind == QuarterKind::Sanctuary && study.annex {
							*pad_index += 1;
							study.queue.push_front((kind, q));
							return;
						}
						exit.write(AppExit::error());
						return;
					}
					high = high.max(y);
					low = low.min(y);
				}
			}
		}
		site.translation.y = high + 0.46;
		// The orchard sits on the bank between piles, below the raised street.
		if kind == QuarterKind::Choir {
			for root in &mut q.trees {
				let world = site.transform_point(*root);
				let Some(y) = ground.composed_height_at(world.xz()) else {
					study.queue.push_front((kind, q));
					return;
				};
				root.y = y - site.translation.y;
			}
		}
		for p in &mut q.parts {
			if p.form == Form::Block
				&& p.rotation == Quat::IDENTITY
				&& p.scale.x >= 3.
				&& p.center.y < -1.5
			{
				let base = p.center.y - p.scale.y * 0.5;
				let extra = (site.translation.y + base - low + 0.5).max(0.);
				p.scale.y += extra;
				p.center.y -= extra * 0.5;
			}
		}
		study.site = site;
		if let Some(root) = capture.root.take() {
			commands.entity(root).despawn();
		}
		capture.weir = q.weir.take();
		capture.court = q.court.take();
		capture.exchange = q.exchange.take();
		capture.fold = q.fold.take();
		capture.orra = q.orra.take();
		capture.vesper = q.vesper.take();
		capture.ports = q.ports.take();
		capture.eclipse = q.eclipse.take();
		capture.overhang = q.overhang.take();
		if let Some(plan) = capture.overhang {
			eprintln!("Overhang seed {}", plan.0);
		}
		capture.ring = q.ring.take();
		if let Some(plan) = capture.ring {
			eprintln!("Ring seed {} {:?}", plan.seed(), plan.style);
		}
		if let Some(plan) = capture.eclipse {
			eprintln!("Eclipse seed {} {:?}", plan.seed, plan.hall);
		}
		capture.last_eye = None;
		capture.floors.clear();
		let root = kit.place(&mut commands, study.site, &q, kind, &mut capture.palette);
		if study.controller {
			traversal::Route::start(&mut commands, study.site, q.views[0]);
		}
		capture.hollow = q.hollow.take();
		if let Some(plan) = capture.ports.as_deref() {
			port::cover(&mut commands, &mut kit, root, *plan);
		}
		planting::place(&mut commands, root, study.site, kind, &q);
		capture.root = Some(root);
		capture.views = q.views.into();
		capture.drawn = 0;
		if let Ok(w) = windows.single() {
			eprintln!(
				"WINDOW {:?} {:?} {:?} scale={}",
				w.mode,
				w.present_mode,
				w.physical_size(),
				w.scale_factor()
			);
		}
		eprintln!("Placed {} parts at {:?}", q.parts.len(), study.site);
	}
	let view = if let Some(r) = &route {
		r.camera()
	} else {
		study
			.walk
			.as_mut()
			.map_or_else(|| capture.views[0], |w| w.view(&keys, time.delta_secs()))
	};
	if capture.palette.catalog.enabled {
		let size = camera.physical_viewport_size().unwrap_or(UVec2::new(1280, 800));
		kit.scene.view(view, size);
		kit.scene.sample = study.audit && capture.drawn + 1 == study.still_frames;
		if kit.scene.sample {
			let owners = capture.palette.catalog.owners();
			let lights = kit.scene.pages.values().map(|p| p.lamps).sum::<usize>();
			eprintln!(
				"RESIDENT {} entities={} owners={} pages={} lights={}",
				view.name,
				owners + kit.scene.pages.len() + lights,
				owners,
				kit.scene.pages.len(),
				lights
			);
		}
	}
	if (capture.weir.is_some()
		|| capture.court.is_some()
		|| capture.exchange.is_some()
		|| capture.fold.is_some()
		|| capture.vesper.is_some()
		|| capture.ports.is_some()
		|| capture.overhang.is_some()
		|| capture.hollow.is_some()
		|| capture.ring.is_some()
		|| capture.eclipse.is_some()
		|| capture.orra.is_some())
		&& capture.last_eye != Some(view.eye)
	{
		capture.last_eye = Some(view.eye);
		capture.select_interiors(&mut commands, &mut kit, study.site, view.eye);
	}
	*t = study.site * Transform::from_translation(view.eye).looking_at(view.target, Vec3::Y);
	if let Projection::Perspective(p) = proj.as_mut() {
		p.fov = view.fov;
	}
	camera.is_active = true;
	if let Some(r) = &mut route {
		if let Some(file) = r.snapshot() {
			commands
				.spawn(Screenshot::primary_window())
				.observe(save_to_disk(study.output.join(file)));
		}
		if let Some(result) = r.sample(
			&study.output,
			camera.physical_viewport_size().unwrap_or_default(),
			ready,
			&kit.scene,
			capture.floors.len(),
		) {
			exit.write(result);
		}
		return;
	}
	if study.controller {
		return;
	}
	if study.walk.is_some() {
		return;
	}
	if let Some(run) = &mut study.bench {
		if !capture.palette.catalog.enabled || kit.scene.pages.is_empty() {
			eprintln!("Benchmark requires the GPU district catalog");
			exit.write(AppExit::error());
			return;
		}
		if run.tick(
			view,
			camera.physical_viewport_size().unwrap_or_default(),
			ready,
			&kit.scene,
			capture.floors.len(),
		) {
			capture.views.pop_front();
			capture.frame = 0;
		}
		return;
	}
	if let Some(seconds) = study.dwell_secs {
		let start = capture.dwell.get_or_insert_with(|| {
			let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
			eprintln!("POSE {} {:.6}", view.name, unix.as_secs_f64());
			std::time::Instant::now()
		});
		if start.elapsed().as_secs_f64() >= seconds {
			capture.views.pop_front();
			capture.frame = 0;
			capture.dwell = None;
		}
		return;
	}
	capture.drawn += 1;
	eprintln!("{} {} {ready}/{}", view.name, capture.drawn, tiles.iter().count());
	let settle = study.still_frames;
	if capture.drawn == settle {
		let file = match capture
			.overhang
			.map(|p| p.0)
			.or_else(|| capture.ring.map(RingPlan::seed))
			.or_else(|| capture.eclipse.map(|p| p.seed))
			.or_else(|| capture.hollow.as_ref().map(HollowPlan::seed))
		{
			Some(seed) if study.series => format!("{}-{}.png", seed, view.name),
			_ => format!("{}.png", view.name),
		};

		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(study.output.join(file)));
	}
	if capture.drawn >= settle + 3 {
		capture.views.pop_front();
		capture.frame = 0;
		capture.drawn = 2;
	}
}
