//! Optional first-person inspection. The same spatial index drives the
//! generated route probes. The production physics controller runs separately.
use super::*;
use std::f32::consts::FRAC_PI_2;
use urbanization_developments::quarters::survey::Survey;

pub(super) struct Walk {
	survey: Survey,
	wing: bool,
	name: &'static str,
	landmarks: Vec<(KeyCode, View)>,
	foot: Vec3,
	start: Vec3,
	hall: Vec3,
	reset_yaw: [f32; 2],
	yaw: f32,
	pitch: f32,
}

const EYE: f32 = 1.62;
const STEP: f32 = 0.2;

impl Walk {
	pub(super) fn new(q: &Quarter) -> Self {
		let pos = |name| q.views.iter().find(|v| v.name == name).unwrap().eye - Vec3::Y * EYE;
		let wing = q.ports.is_some();
		let arcade = q.ring.is_some_and(|plan| plan.style == RingStyle::Arcade);
		let suns = q.views.iter().any(|v| v.name == "sun-gate");
		let (start, hall, yaw) = if suns {
			(pos("sun-gate"), pos("sun-court"), 0.)
		} else if q.hollow.is_some() {
			let v = q.views.iter().find(|v| v.name == "hollow-shop").unwrap();
			let d = v.target - v.eye;
			(pos("hollow-shop"), pos("hollow-home"), (-d.x).atan2(-d.z))
		} else if q.overhang.is_some() {
			(pos("overhang-lane"), pos("overhang-high"), 0.)
		} else if q.ring.is_some() {
			(pos("ring-entry"), pos(if arcade { "ring-upper" } else { "ring-roof" }), 0.)
		} else if wing {
			(pos("meridian-landing"), pos("meridian-screen"), -FRAC_PI_2)
		} else {
			(pos("eclipse-bridge"), pos("eclipse-crescent"), 0.)
		};
		let chime = q.views.iter().any(|v| v.name == "bell-foot");
		let landmarks = if suns {
			Some(["sun-well", "sun-crown", "sun-room"])
		} else if chime {
			Some(["gallery", "hollow-stair", "bell-foot"])
		} else if q.hollow.is_some() {
			Some([
				if q.views.iter().any(|v| v.name == "garden") {
					"garden"
				} else if q.views.iter().any(|v| v.name == "hollow-crossing") {
					"hollow-crossing"
				} else {
					"work-aisle"
				},
				"hollow-stair",
				if q.views.iter().any(|v| v.name == "roof-stair") {
					"roof-stair"
				} else {
					"hollow-shop"
				},
			])
		} else if q.overhang.is_some() {
			Some(["overhang-walk", "overhang-stair", "overhang-office"])
		} else if q.ring.is_some() {
			Some([if arcade { "ring-stalls" } else { "ring-span" }, "ring-stair", "ring-court"])
		} else if q.eclipse.is_some() {
			Some(["eclipse-low", "eclipse-turn", "eclipse-nave"])
		} else {
			None
		};
		let mut landmarks: Vec<_> = landmarks
			.into_iter()
			.flat_map(|names| [KeyCode::KeyL, KeyCode::KeyT, KeyCode::KeyN].into_iter().zip(names))
			.map(|(key, name)| (key, *q.views.iter().find(|v| v.name == name).unwrap()))
			.collect();
		if suns {
			for (key, name) in [
				(KeyCode::KeyG, "sun-garden"),
				(KeyCode::KeyB, "sun-bridge"),
				(KeyCode::KeyK, "sun-library"),
				(KeyCode::KeyM, "sun-lane"),
				(KeyCode::KeyP, "sun-cross"),
			] {
				landmarks.push((key, *q.views.iter().find(|v| v.name == name).unwrap()));
			}
		}
		if chime {
			for (key, name) in [
				(KeyCode::KeyG, "orchard"),
				(KeyCode::KeyK, "kitchen"),
				(KeyCode::KeyB, "fork"),
				(KeyCode::KeyM, "merchant"),
			] {
				if let Some(view) = q.views.iter().find(|v| v.name == name) {
					landmarks.push((key, *view));
				}
			}
		}
		if q.waterfront.is_some() {
			for (key, name) in [
				(KeyCode::KeyB, "causeway"),
				(KeyCode::KeyG, "landing"),
				(KeyCode::KeyK, "quay-kitchen"),
				(KeyCode::KeyM, "water-gate"),
			] {
				if let Some(view) = q.views.iter().find(|v| v.name == name) {
					landmarks.push((key, *view));
				}
			}
		}
		if q.river_house.is_some() {
			for (key, name) in [
				(KeyCode::KeyP, "stone-street"),
				(KeyCode::KeyU, "stone-shop"),
				(KeyCode::KeyI, "stone-loft"),
			] {
				if let Some(view) = q.views.iter().find(|v| v.name == name) {
					landmarks.push((key, *view));
				}
			}
		}
		let mut parts = q.parts.clone();
		if let Some(plan) = &q.hollow {
			for id in plan.rooms() {
				parts.extend(plan.detail(id).parts);
			}
		}
		if let Some(plan) = q.overhang {
			for w in plan.rooms() {
				parts.extend(plan.detail(w).parts);
			}
		}
		if let Some(plan) = q.ring {
			for id in plan.rooms() {
				parts.extend(plan.detail(id).parts);
			}
		}
		if let Some(plan) = q.eclipse {
			for id in plan.rooms() {
				parts.extend(plan.detail(id).parts);
			}
		}
		if let Some(plan) = q.ports.as_deref() {
			for room in plan.rooms() {
				parts.extend(plan.detail(room).parts);
			}
		}
		let mut walk = Self {
			survey: Survey::new(parts),
			name: if suns {
				"sun-walk"
			} else if q.hollow.is_some() {
				"hollow-walk"
			} else if q.overhang.is_some() {
				"overhang-walkthrough"
			} else if q.ring.is_some() {
				"ring-walk"
			} else if wing {
				"meridian-walk"
			} else {
				"eclipse-walk"
			},
			landmarks,
			wing,
			foot: start,
			start,
			hall,
			reset_yaw: if q.hollow.is_some() {
				let v = q.views.iter().find(|v| v.name == "hollow-home").unwrap();
				let d = v.target - v.eye;
				[yaw, (-d.x).atan2(-d.z)]
			} else {
				[0., 0.]
			},
			yaw,
			pitch: 0.,
		};
		walk.advance(Vec3::ZERO);
		walk.start = walk.foot;
		walk
	}

	fn advance(&mut self, delta: Vec3) {
		let p = self.foot + delta;
		// Each seed can put the first crossing in a different pier.
		// Keep the initial approach and its turn into the stair accessible.
		let x = p.x.abs();
		let crossing = p.y <= self.start.y + STEP
			&& (18.0..=35.3).contains(&x)
			&& (self.start.z - 3.2..=self.start.z + 1.1).contains(&p.z);
		let stairs = (24.4..=33.4).contains(&x) && (-17.1..=-2.).contains(&p.z);
		let gallery = x >= 33.4 && p.y >= self.hall.y - STEP;
		if self.wing && !(crossing || stairs || gallery) {
			return;
		}
		if let Some(foot) = self.survey.step(p) {
			self.foot = foot;
		}
	}

	// Follow the intended heading through oblique landings. Moving in
	// world X first can put the foot into a rail even when the diagonal
	// step is clear. Slide along an axis only if that stride is blocked.
	fn stride(&mut self, delta: Vec3) {
		let from = self.foot;
		self.advance(delta);
		if self.foot == from && delta.x != 0. && delta.z != 0. {
			self.advance(Vec3::X * delta.x);
			self.advance(Vec3::Z * delta.z);
		}
	}

	pub(super) fn view(&mut self, keys: &ButtonInput<KeyCode>, dt: f32) -> View {
		use KeyCode::*;
		if keys.just_pressed(KeyR) || keys.just_pressed(KeyF) || self.wing && keys.just_pressed(Tab)
		{
			let side = if self.wing {
				self.foot.x.signum() * if keys.just_pressed(Tab) { -1. } else { 1. }
			} else {
				1.
			};
			self.foot = if keys.just_pressed(KeyF) { self.hall } else { self.start };
			self.foot.x *= side;
			self.pitch = 0.;
			self.yaw = if !self.wing {
				self.reset_yaw[usize::from(keys.just_pressed(KeyF))]
			} else if keys.just_pressed(KeyF) {
				-2. * side
			} else {
				-FRAC_PI_2 * side
			};
		}
		for &(key, view) in &self.landmarks {
			if keys.just_pressed(key) {
				if let Some(foot) = self.survey.step(view.eye - Vec3::Y * EYE) {
					self.foot = foot;
					let forward = (view.target - view.eye).normalize();
					self.yaw = (-forward.x).atan2(-forward.z);
					self.pitch = forward.y.asin();
				}
			}
		}
		let axis = |a, b| (keys.pressed(a) as i32 - keys.pressed(b) as i32) as f32;
		let dt = dt.min(0.1);
		self.yaw += axis(ArrowLeft, ArrowRight) * dt * 1.75;
		self.pitch = (self.pitch + axis(ArrowUp, ArrowDown) * dt * 1.4).clamp(-1.4, 1.4);
		let turn = Quat::from_rotation_y(self.yaw);
		let stride =
			turn * vec3(axis(KeyD, KeyA), 0., axis(KeyS, KeyW)).normalize_or_zero() * (dt * 3.6);
		let n = (stride.length() / 0.065).ceil() as usize;
		for _ in 0..n {
			self.stride(stride / n as f32);
		}
		let eye = self.foot + Vec3::Y * EYE;
		View {
			name: self.name,
			eye,
			target: eye - turn * Quat::from_rotation_x(self.pitch) * Vec3::Z,
			fov: 1.23,
		}
	}
}

#[test]
fn walk_both_wings_from_the_crossing_and_back() {
	for seed in [0, 73, 114] {
		let mut walk = Walk::new(&Quarter::meridian(seed, MeridianVault::Marble));
		for side in [1., -1.] {
			let mut path = vec![(walk.start.x, walk.start.z), (26.4, walk.start.z), (26.4, -5.3)];
			for i in 0..4 {
				path.extend([(26.4, -16.6), (30.5, -16.6), (30.5, -5.)]);
				if i < 3 {
					path.push((26.4, -5.));
				}
			}
			path.extend([
				(38.6, -5.),
				(38.6, 4.),
				(48.48, 4.),
				(48.48, 6.6),
				(48.48, 4.),
				(38.6, 4.),
				(38.6, -44.),
				(48.48, -44.),
				(48.48, -46.6),
			]);
			walk.foot = walk.start;
			walk.foot.x *= side;
			for &(x, z) in path.iter().chain(path.iter().rev()) {
				let target = vec2(side * x, z);
				let d = target - walk.foot.xz();
				let n = (d.length() / 0.055).ceil() as usize;
				for _ in 0..n {
					walk.advance(vec3(d.x, 0., d.y) / n as f32);
				}
				assert!(
					walk.foot.xz().distance(target) < 0.01,
					"{:?} heading to {target:?}",
					walk.foot
				);
				if x > 34. {
					assert!((walk.foot.y - walk.hall.y).abs() < 0.05);
				}
			}
			assert!((walk.foot.y - walk.start.y).abs() < 0.01);
		}
	}
}

#[test]
fn wing_controls_follow_the_selected_side() {
	let mut walk = Walk::new(&Quarter::meridian(73, MeridianVault::Marble));
	let mut keys = ButtonInput::default();
	keys.press(KeyCode::KeyW);
	let first = walk.view(&keys, 0.1);
	assert!(first.eye.x > walk.start.x && first.target.x > first.eye.x);
	keys.reset_all();
	for (key, expected) in
		[(KeyCode::Tab, walk.start), (KeyCode::KeyF, walk.hall), (KeyCode::KeyR, walk.start)]
	{
		keys.press(key);
		let view = walk.view(&keys, 0.016);
		assert!(view.eye.distance(expected.with_x(-expected.x) + Vec3::Y * EYE) < 0.001);
		assert!(view.target.x < view.eye.x);
		keys.reset_all();
	}
}

#[test]
fn eclipse_walk_climbs_both_flights_from_the_bridge() {
	let mut walk = Walk::new(&Quarter::generate(QuarterKind::Eclipse, 73));
	let mut keys = ButtonInput::default();
	keys.press(KeyCode::KeyF);
	assert!((walk.view(&keys, 0.016).eye.y - 17.18).abs() < 0.01);
	keys.reset_all();
	keys.press(KeyCode::KeyR);
	walk.view(&keys, 0.016);
	let mut path = vec![walk.foot.xz(), vec2(0., 7.5)];
	let polar =
		|angle: f32, r: f32| vec2(angle.to_radians().sin() * r, angle.to_radians().cos() * r - 5.);
	for side in [1., -1.] {
		let mut leg: Vec<_> = (1..=152).map(|i| polar(side * i as f32, 12.5)).collect();
		leg.push(polar(side * 152., 9.4));
		if side < 0. {
			leg.reverse();
			path.extend((153..=207).map(|i| polar(i as f32, 9.4)));
		}
		path.extend(leg);
	}
	path.push(vec2(0., 7.5));
	path.push(walk.start.xz());
	let mut high = 0f32;
	for target in path {
		let d = target - walk.foot.xz();
		let n = (d.length() / 0.058).ceil() as usize;
		for _ in 0..n {
			walk.advance(vec3(d.x, 0., d.y) / n as f32);
		}
		assert!(walk.foot.xz().distance(target) < 0.02, "{:?} heading to {target:?}", walk.foot);
		high = high.max(walk.foot.y);
	}
	assert!((high - 15.589).abs() < 0.01);
	assert!(walk.foot.distance(walk.start) < 0.02);
}

#[test]
fn hall_landmarks_are_on_walkable_floors() {
	for kind in [QuarterKind::Halles, QuarterKind::Eclipse, QuarterKind::Bourse] {
		for seed in [73, 0, 114, 4, 6, 1] {
			let q = Quarter::generate(kind, seed);
			let mut walk = Walk::new(&q);
			assert_eq!(walk.landmarks.len(), 3);
			for (key, view) in walk.landmarks.clone() {
				let mut keys = ButtonInput::default();
				keys.press(key);
				let result = walk.view(&keys, 0.016);
				assert!(result.eye.distance(view.eye) < 0.08, "{seed} {key:?} {:?}", result.eye);
				assert!(
					(result.target - result.eye).dot((view.target - view.eye).normalize()) > 0.999
				);
			}
		}
	}
}

#[test]
fn ring_walk_reaches_the_roof_and_returns_through_the_shops() {
	for seed in [73, 114, 0] {
		for side in [1., -1.] {
			let plan = RingPlan::with_style(seed, RingStyle::Suspended);
			let mut walk = Walk::new(&Quarter::ring(plan));
			let point = |a: f32, r: f32| {
				let (s, c) = a.to_radians().sin_cos();
				vec2(side * s, c) * r
			};
			let mut route = vec![walk.start.xz()];
			route.extend((0..=4).map(|i| point(i as f32 * 9., 12.)));
			for floor in 0..3 {
				route.push(point(36., 8.67));
				route.extend((0..25).map(|j| point(46.5 + 3. * j as f32, 8.67)));
				route.push(point(126., 8.67));
				route.push(point(126., 12.));
				if floor < 2 {
					// Pass through the shop at the top of the stairs, follow
					// the freight loop and rejoin the next run via a second shop.
					route.extend((4..=14).rev().map(|i| point(i as f32 * 9., 22.16)));
					route.push(point(36., 12.));
				}
			}
			route.extend((0..14).rev().map(|i| point(i as f32 * 9., 12.)));
			check_round_trip(&mut walk, route, seed);
		}
	}
}

#[test]
fn arcade_walk_climbs_both_stairs_and_returns() {
	for seed in [1, 73] {
		let plan = RingPlan::with_style(seed, RingStyle::Arcade);
		for side in [-1., 1.] {
			let mut walk = Walk::new(&Quarter::ring(plan));
			let x = side * 8.39;
			let mut route = vec![walk.start.xz(), vec2(0., 12.)];
			let gallery = |a: f32| vec2(side * a.to_radians().sin(), a.to_radians().cos()) * 12.;
			route.extend((1..=5).map(|i| gallery(9. * i as f32)));
			for level in 0..2 {
				route.extend([vec2(x, 8.6), vec2(x, -8.6)]);
				if level == 0 {
					route.extend((5..=15).rev().map(|i| gallery(9. * i as f32)));
				}
			}
			route.extend((0..=15).rev().map(|i| gallery(9. * i as f32)));
			check_round_trip(&mut walk, route, seed);
		}
	}
}

#[cfg(test)]
fn check_round_trip(walk: &mut Walk, mut route: Vec<Vec2>, seed: u32) {
	for expected in [walk.hall, walk.start] {
		for &target in &route {
			let d = target - walk.foot.xz();
			let k = (d.length() / 0.056).ceil().max(1.);
			for _ in 0..k as usize {
				walk.stride(vec3(d.x, 0., d.y) / k);
			}
			assert!(
				walk.foot.xz().distance(target) < 0.01,
				"seed {seed}, {:?} heading to {target:?}",
				walk.foot
			);
		}
		route.reverse();
		assert!(walk.foot.distance(expected) < 0.05);
	}
}

#[test]
fn overhang_walk_crosses_both_high_streets_and_returns() {
	overhang_round_trips([0, 73, 114]);
}

#[test]
#[ignore = "Both stair approaches on each of 512 sites"]
fn overhang_walk_corpus() {
	overhang_round_trips(0..512);
}

#[cfg(test)]
fn overhang_round_trips(seeds: impl IntoIterator<Item = u32>) {
	for seed in seeds {
		let q = Quarter::generate(QuarterKind::Bourse, seed);
		for end in [-1., 1.] {
			let mut walk = Walk::new(&q);
			let mut route = vec![walk.start.xz(), vec2(20.1, 34.)];
			let mut side = 1.;
			for level in 1..=5 {
				route.extend([
					vec2(side * 20.1, end * 25.),
					vec2(side * 24.5, end * 25.),
					vec2(side * 24.5, end * 6.85),
					vec2(side * 20.1, end * 6.85),
				]);
				if level == 2 || level == 4 {
					let z = q.overhang.unwrap().promenade(level).unwrap();
					route.push(vec2(side * 20.1, z));
					side *= -1.;
					route.push(vec2(side * 20.1, z));
				}
			}
			route.push(walk.hall.xz());
			check_round_trip(&mut walk, route, seed);
		}
	}
}

#[test]
fn hollow_walk_round_trip_via_both_flights_and_the_span() {
	market_walk(MarketTradition::Hollow);
}

#[test]
fn ridge_walk_climbs_to_the_residence_and_returns() {
	market_walk(MarketTradition::Ridge);
}

#[test]
fn confluence_walk_climbs_to_the_highest_loft_and_returns() {
	market_walk(MarketTradition::Confluence);
}

#[cfg(test)]
fn market_walk(tradition: MarketTradition) {
	use urbanization_developments::{PadPlan, SiteGround};
	struct Slope;
	impl SiteGround for Slope {
		fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
			Some(80. - 0.115 * x + 0.07 * z)
		}
		fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
			false
		}
	}
	let seeds =
		if tradition == MarketTradition::Ridge { [17, 28, 102, 375] } else { [0, 51, 73, 389] };
	for seed in seeds {
		let (q, _) = Quarter::hillside_with(&mut Slope, seed, tradition).unwrap();
		let mut walk = Walk::new(&q);
		let view = |name| q.views.iter().find(|v| v.name == name).unwrap();
		let stair = view("hollow-stair");
		let start = walk.start.xz();
		let foot = stair.eye.xz();
		let rear = stair.target.xz();
		let landing = rear - (rear - foot).normalize() * 0.48;
		let axis = (rear - foot).normalize();
		let shift = ((start - foot) - axis * (start - foot).dot(axis)).normalize() * 0.965;
		let hall = walk.hall.xz();
		let mut route = vec![start];
		let flight = [foot, landing, landing + shift, foot + shift, hall];
		route.extend(flight);
		if tradition == MarketTradition::Hollow {
			let door = view("hollow-crossing").eye.xz();
			let span = view("hollow-span").eye.xz();
			route.extend([door, span, door, hall]);
		} else if tradition == MarketTradition::Ridge {
			let garden = view("return").eye.xz();
			route.push(garden);
			if let Some(lane) = q.views.iter().find(|v| v.name == "garden-lane") {
				route.extend([lane.eye.xz(), lane.target.xz(), lane.eye.xz(), garden]);
			} else {
				assert_eq!(seed, 17);
			}
			route.push(hall);
		} else if walk.hall.y - walk.start.y > 4. {
			route.extend(flight);
		}
		check_round_trip(&mut walk, route, seed);
		if tradition == MarketTradition::Ridge {
			// N starts at a second stair, often in a different house.
			let mut keys = ButtonInput::default();
			keys.press(KeyCode::KeyN);
			walk.view(&keys, 0.);
			let stair = view("roof-stair");
			assert!(walk.foot.distance(stair.eye - Vec3::Y * EYE) < 0.05);
			walk.start = walk.foot;
			walk.hall = view("roof-seat").eye - Vec3::Y * EYE;
			let front = walk.start.xz();
			let back = stair.target.xz();
			let axis = (back - front).normalize();
			let turn = back - axis * 0.48;
			let across = (walk.hall.xz() - front).normalize() * 0.965;
			check_round_trip(
				&mut walk,
				vec![front, turn, turn + across, front + across, view("roof-seat").eye.xz()],
				seed,
			);
		}
	}
}

#[test]
fn chime_walk_crosses_the_gallery_and_climbs_the_belfry() {
	for seed in [0, 17, 73, 102] {
		let q = Quarter::generate(QuarterKind::OldCity, seed);
		let mut walk = Walk::new(&q);
		let view = |name| q.views.iter().find(|v| v.name == name).unwrap();
		let stair = view("hollow-stair");
		let foot = stair.eye.xz();
		let rear = stair.target.xz();
		let axis = (rear - foot).normalize();
		let shift = walk.start.xz() - foot;
		let step = (shift - axis * shift.dot(axis)).normalize() * 0.965;
		let turn = rear - axis * 0.48;
		let mut route = vec![walk.start.xz(), foot, turn, turn + step, foot + step, walk.hall.xz()];
		let gallery = view("gallery");
		route.extend([
			gallery.eye.xz(),
			gallery.target.xz(),
			view("neighbor").eye.xz(),
			gallery.target.xz(),
			gallery.eye.xz(),
			walk.hall.xz(),
		]);
		check_round_trip(&mut walk, route, seed);
		let mut keys = ButtonInput::default();
		keys.press(KeyCode::KeyN);
		walk.view(&keys, 0.);
		walk.start = walk.foot;
		walk.hall = view("bell-walk").eye - Vec3::Y * EYE;
		let foot = walk.start.xz();
		assert!(foot.distance(view("bell-foot").eye.xz()) < 0.01);
		let far = view("bell-turn").eye.xz();
		let upper = view("bell-landing").eye.xz();
		let hall = walk.hall.xz();
		check_round_trip(&mut walk, vec![foot, far, Vec2::new(upper.x, far.y), upper, hall], seed);
	}
}

#[test]
fn chime_walk_visits_the_new_landings_and_crosses_the_merchant_house() {
	for seed in [0, 1, 2] {
		let q = Quarter::generate(QuarterKind::OldCity, seed);
		let mut walk = Walk::new(&q);
		for (key, name) in [
			(KeyCode::KeyG, "orchard"),
			(KeyCode::KeyB, "fork"),
			(KeyCode::KeyK, "kitchen"),
			(KeyCode::KeyM, "merchant"),
		] {
			let mut keys = ButtonInput::default();
			keys.press(key);
			walk.view(&keys, 0.);
			let shot = q.views.iter().find(|v| v.name == name).unwrap();
			assert!(walk.foot.xz().distance(shot.eye.xz()) < 0.01, "{name} in seed {seed}");
			if name == "merchant" {
				walk.start = walk.foot;
				walk.hall = shot.target.with_y(walk.start.y);
				let route = vec![walk.start.xz(), walk.hall.xz()];
				check_round_trip(&mut walk, route, seed);
			}
		}
	}
}

#[test]
fn hollow_walk_returns_through_the_lower_galleries() {
	use urbanization_developments::{PadPlan, SiteGround};
	struct Site(bool);
	impl SiteGround for Site {
		fn height_at(&mut self, x: f32, z: f32) -> Option<f32> {
			Some(if self.0 && x > 50. {
				72. - (x - 50.) * 0.08
			} else {
				80. - 0.115 * x + 0.07 * z
			})
		}
		fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
			false
		}
		fn water_surface_at(&mut self, x: f32, _: f32) -> Option<f32> {
			(self.0 && x > 50.).then_some(74.)
		}
	}
	for wet in [true, false] {
		let (q, _) = Quarter::hillside_with(&mut Site(wet), 73, MarketTradition::Hollow).unwrap();
		let w = q.waterfront.unwrap();
		assert_eq!(w.wet, wet);
		let mut walk = Walk::new(&q);
		for (key, name) in [
			(KeyCode::KeyP, "stone-street"),
			(KeyCode::KeyU, "stone-shop"),
			(KeyCode::KeyI, "stone-loft"),
			(KeyCode::KeyB, "causeway"),
			(KeyCode::KeyG, "landing"),
			(KeyCode::KeyK, "quay-kitchen"),
			(KeyCode::KeyM, "water-gate"),
		] {
			let mut keys = ButtonInput::default();
			keys.press(key);
			let target = q.views.iter().find(|v| v.name == name).unwrap().eye;
			assert!(walk.view(&keys, 0.).eye.distance(target) < 0.01);
			assert!(walk.survey.step(walk.foot).is_some());
		}
		let house = q.river_house.unwrap();
		let stone = |x, z| house.point(x, 0., z).xz();
		walk.start = house.street;
		walk.foot = house.street;
		walk.hall = house.point(-0.67, 2.88, 0.);
		check_round_trip(
			&mut walk,
			vec![
				house.street.xz(),
				stone(0., -2.24),
				stone(2.525, -2.24),
				stone(2.525, 2.24),
				stone(1.56, 2.24),
				stone(1.56, -2.24),
				stone(-0.67, -2.24),
				stone(-0.67, 0.),
			],
			73,
		);
		let pos = |x, z| (w.origin + Quat::from_rotation_y(w.yaw) * vec3(x, 0., z)).xz();
		walk.start = w.start;
		walk.foot = walk.start;
		walk.hall = w.start;
		let route = vec![
			w.start.xz(),
			pos(0., 1.25),
			pos(9.08, 1.25),
			pos(9.08, 11.),
			pos(5.15, 11.),
			pos(5.15, 2.),
			pos(-5.15, 2.),
			pos(-5.15, 11.),
			pos(-9.08, 11.),
			pos(-9.08, 1.25),
			pos(0., 1.25),
			w.start.xz(),
		];
		check_round_trip(&mut walk, route, 73);
	}
}

#[test]
fn two_suns_returns_to_the_gate_and_reaches_each_landmark() {
	use urbanization_developments::quarters::SunCrown;
	for style in [SunCrown::Domes, SunCrown::Vanes] {
		let q = Quarter::two_suns(73, style);
		let mut walk = Walk::new(&q);
		let route = vec![walk.start.xz(), walk.hall.xz()];
		check_round_trip(&mut walk, route, 73);
		for (key, name) in [
			(KeyCode::KeyL, "sun-well"),
			(KeyCode::KeyN, "sun-room"),
			(KeyCode::KeyG, "sun-garden"),
			(KeyCode::KeyB, "sun-bridge"),
			(KeyCode::KeyK, "sun-library"),
			(KeyCode::KeyM, "sun-lane"),
			(KeyCode::KeyP, "sun-cross"),
			(KeyCode::KeyT, "sun-crown"),
		] {
			let mut keys = ButtonInput::default();
			keys.press(key);
			let eye = q.views.iter().find(|view| view.name == name).unwrap().eye;
			assert!(walk.view(&keys, 0.).eye.distance(eye) < 0.01, "{name}");
		}
	}
}
