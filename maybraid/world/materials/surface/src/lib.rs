//! Common surface lighting and process-wide, cold-start renderer experiments.
//! No per-draw mode branches or per-frame environment reads.
use bevy::{
	prelude::*,
	shader::{load_shader_library, ShaderDefVal},
};
use std::sync::LazyLock;

mod isolation;

#[derive(Debug, Default, PartialEq)]
struct Options {
	flat: bool,
	unlit: bool,
	painted: bool,
	reference: bool,
	no_fog: bool,
	no_receive: bool,
	no_edges: bool,
	no_pom: bool,
	tree_depth: Option<bool>,
	prepass_only: bool,
	empty: bool,
}

impl Options {
	// The reference and list-isolation controls retain their original draw order.
	// Camera compatibility and pipeline readiness are checked per view.
	fn shared_depth(&self) -> bool {
		self.tree_depth.unwrap_or(!self.reference && !self.empty && !self.prepass_only)
	}

	fn parse(list: &str) -> Result<Self, String> {
		let mut o = Self::default();
		for name in list.split(',').map(str::trim) {
			match name {
				"" => (),
				"flat" => o.flat = true,
				"unlit" => o.unlit = true,
				"painted" => o.painted = true,
				"reference" => o.reference = true,
				"fog-off" => o.no_fog = true,
				"receive-off" => o.no_receive = true,
				"edges-off" => o.no_edges = true,
				"pom-off" => o.no_pom = true,
				"tree-depth" | "local-depth" => {
					let shared = name == "tree-depth";
					if o.tree_depth.replace(shared).is_some_and(|old| old != shared) {
						return Err("conflicting camera depth modes".into());
					}
				}
				"prepass-only" => o.prepass_only = true,
				"empty" => o.empty = true,
				_ => return Err(format!("unknown option {name:?}")),
			}
		}
		if [o.flat, o.unlit, o.painted, o.prepass_only, o.empty]
			.into_iter()
			.filter(|b| *b)
			.count() > 1
			|| ((o.empty || o.prepass_only) && o.shared_depth())
		{
			return Err("incompatible world rendering options".into());
		}
		Ok(o)
	}
}

static OPTIONS: LazyLock<Options> = LazyLock::new(|| {
	let list = std::env::var("MAYBRAID_WORLD_RENDER").unwrap_or_default();
	Options::parse(&list).unwrap_or_else(|error| panic!("MAYBRAID_WORLD_RENDER {list:?}: {error}"))
});

/// Apply only to camera material stages. Shadow casters stay unchanged.
pub fn specialize(defs: &mut Vec<ShaderDefVal>) {
	let o = &*OPTIONS;
	for (flag, enabled) in [
		("WORLD_FLAT", o.flat),
		("WORLD_UNLIT", o.unlit),
		("WORLD_PAINTED", o.painted),
		("WORLD_REFERENCE", o.reference),
		("WORLD_NO_FOG", o.no_fog),
		("WORLD_NO_RECEIVE", o.no_receive),
		("WORLD_NO_EDGES", o.no_edges),
		("WORLD_NO_POM", o.no_pom),
		("WORLD_TREE_DEPTH", o.shared_depth()),
	] {
		if enabled {
			defs.push(ShaderDefVal::Bool(flag.into(), true));
		}
	}
}

pub fn tree_depth() -> bool {
	OPTIONS.shared_depth()
}

struct SurfacePlugin;
impl Plugin for SurfacePlugin {
	fn build(&self, app: &mut App) {
		load_shader_library!(app, "lighting.wesl");
		load_shader_library!(app, "mesh.wesl");
		info!(shared_depth = tree_depth(), "world surface options {:?}", *OPTIONS);
		if OPTIONS.empty || OPTIONS.prepass_only {
			isolation::install(app, OPTIONS.empty);
		}
	}
}

/// Materials can also run in independent playgrounds.
pub fn register(app: &mut App) {
	// Headless worlds install building materials for generation without
	// initializing shader assets. Loading a shader library there panics.
	if app.world().contains_resource::<Assets<Shader>>() && !app.is_plugin_added::<SurfacePlugin>()
	{
		app.add_plugins(SurfacePlugin);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn defaults_preserve_all_draws_and_effects() {
		assert_eq!(Options::parse("").unwrap(), Options::default());
	}
	#[test]
	fn depth_preference_respects_control_runs() {
		for (args, shared) in [
			("", true),
			("local-depth", false),
			("tree-depth", true),
			("reference", false),
			("reference,tree-depth", true),
			("empty", false),
			("prepass-only", false),
		] {
			assert_eq!(Options::parse(args).map(|o| o.shared_depth()), Ok(shared), "{args}");
		}
		assert!(Options::parse("local-depth,tree-depth").is_err());
	}

	#[test]
	fn reject_ambiguous_captures() {
		for bad in ["empty,tree-depth", "flat,painted", "prepass-only,unlit", "fog-of"] {
			assert!(Options::parse(bad).is_err());
		}
		let o = Options::parse("receive-off, pom-off,tree-depth").unwrap();
		assert!(o.no_receive && o.no_pom && o.shared_depth() && !o.no_fog);
	}
}
