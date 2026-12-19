//! Repaint, commit and render counters, switched on by environment flags.

use super::{CommitStats, RepaintStats, ShellRenderStats};
use std::time::Instant;

pub(crate) struct Diagnostics {
    pub(crate) repaint: RepaintStats,
    pub(crate) repaint_enabled: bool,
    pub(crate) last_repaint_log: Instant,
    pub(crate) commit: CommitStats,
    pub(crate) commit_enabled: bool,
    pub(crate) last_commit_log: Instant,
    pub(crate) render: ShellRenderStats,
    pub(crate) render_enabled: bool,
    pub(crate) last_render_log: Instant,
    pub(crate) commit_info_until: Instant,
}
