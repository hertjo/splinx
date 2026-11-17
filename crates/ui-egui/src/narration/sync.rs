//! Two-way sync between the Narration panel and the script's `sx.voiceover` calls: the source edits themselves are
//! [`splinx_doc::pysource`]'s; the panel's commands are `narration.script.edit` and `narration.script.move`
//! ([`super::script_edit`], [`super::script_move`]).

pub use splinx_doc::pysource::*;
