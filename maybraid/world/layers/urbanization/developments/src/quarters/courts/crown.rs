//! Street furniture shared with the Crown of the Ridge.
use super::*;

pub(in crate::quarters) fn seat(q: &mut Quarter) {
	bench(q);
}
pub(in crate::quarters) fn lamp_post(q: &mut Quarter) {
	lantern(q);
}
pub(in crate::quarters) fn basin(q: &mut Quarter) {
	fountain(q);
}
pub(in crate::quarters) fn globe(q: &mut Quarter) {
	commons::armillary(q);
}
pub(in crate::quarters) fn bed(q: &mut Quarter) {
	green::planter(q);
}
pub(in crate::quarters) fn parlour(q: &mut Quarter) {
	home(q);
}
