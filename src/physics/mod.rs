//! Physics: what a machine does on the ground, worked out from its item alone, without the game. `rig` reads the item (bodies, wheels, track
//! pair, drive); `report` gives the standstill figures (balance, wheel loads, springs, tip angles, gearing, flags); `sim` drives it on a test
//! ground (settle, launch, brake, turn, climb, tilt) and records what each wheel does. `variant` works the same out for the item as it would be:
//! keys changed, a payload in the bed, the joints posed; `road` checks the axle groups against the Australian (NHVR) mass limits.
//!
//! The figures follow the game where Physics Lab (a code mod that reads the game's own wheel state) measured it; the rest is plain mechanics of
//! what the keys describe, and the game's soft ground (sinkage, shear, compaction) is not modelled: the test ground is firm.
// the Physics tab reads the support polygon, the samples and the like; a build without the window reports only the text
#![cfg_attr(not(feature = "native"), allow(dead_code))]
pub mod math;
pub mod report;
pub mod ratings;
pub mod pdf;
pub mod sheet;
pub mod rig;
pub mod road;
pub mod sim;
pub mod variant;

pub use report::report;
