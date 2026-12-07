//! [`HcsgStorage`]: completed, immutable values shared across threads.

mod diagnostics;
mod eviction;
mod reads;
pub(in crate::hcsg) mod store;
mod writes;

use std::sync::Arc;

use bevy::prelude::Resource;

use store::Registry;

/// Any value HCSG can store.
pub trait HcsgValue: Send + Sync + 'static {}

impl<T: Send + Sync + 'static> HcsgValue for T {}

/// A lock was held elsewhere. Retry next frame; this is never "empty".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

/// Cloneable handle over one [`NodeStore`](super::node_store::NodeStore) of `Arc<T>` per type.
///
/// The registry lock is held only long enough to clone a store's `Arc`; a
/// store's lock only for lookup and publication. Neither is held while a
/// value is generated. Values never change once published: replacing one
/// publishes a new [`Version`](crate::gen::Version) from a counter shared by every store.
///
/// ## Reads
///
/// Frame and main-thread code must use [`Self::try_entry`], [`Self::try_entries`],
/// [`Self::try_overlapping`], and [`Self::try_membership_revision`]. They return [`Busy`] while the worker
/// or eviction sweep holds a store lock.
///
/// Blocking reads ([`Self::get`], [`Self::entry`], [`Self::overlapping`],
/// [`Self::membership_revision`], [`Self::contains`], [`Self::len`]) are for
/// the generation worker (via [`GenerationContext`](super::context::GenerationContext))
/// and for tests that drive storage directly. Production frame code should
/// still prefer the `try_*` methods. [`Self::clear`] and [`Self::remove`] are
/// test and setup helpers; production clears stores through session restart
/// ([`Self::clear_derived`]); the worker evicts through internal sweeps.
#[derive(Resource, Clone, Default)]
pub struct HcsgStorage(Arc<Registry>);

impl HcsgStorage {
	/// Sets the demand reference for invalidating subscriptions on publish.
	/// Called by runtime initialization after both storage and demand are created.
	pub(crate) fn set_demand(&self, demand: super::demand::HcsgDemand) {
		*self.0.demand.write().unwrap() = Some(demand);
	}

	pub(in crate::hcsg) fn same_storage(&self, other: &Self) -> bool {
		Arc::ptr_eq(&self.0, &other.0)
	}
}
