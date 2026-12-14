// SPDX-License-Identifier: GPL-3.0-or-later
//! The Surface Duo 2's speaker profile ([`chain`]) as a LADSPA plugin, the kind PipeWire's filter
//! chain loads (dist/50-duo2-speakers.conf). Written here rather than put together from packaged
//! plugins so the phone needs none, and so its ceiling has tests.

pub mod chain;
pub mod dsp;
mod ladspa;
