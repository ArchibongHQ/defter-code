//! Skills as `AGENT.md` — Phase 1 slice 1.6.
//!
//! Implements plan §2.7 and the frozen skill-frontmatter contract v1.0
//! (`docs/contracts/04-skill-frontmatter.md`):
//!
//! * [`SkillIndex::load`] — L0 index (name + description only, in every
//!   prompt) with the L0 budget enforced: top-N by rank, never a
//!   silently truncated description.
//! * [`SkillIndex::load_body`] — L1 full skill body on demand.
//! * [`SkillIndex::load_reference`] — L2 reference/support files on
//!   demand (`references/` / `templates/` / `scripts/`).
//! * [`load_repo_agents_md`] — the repo-root `AGENTS.md` (middle prompt
//!   tier).
//! * [`load_bundled_library`] / [`load_user_or_bundled`] — the bundled
//!   starter library (approved seed v1) as the default when no user
//!   library exists.
//! * [`licence_check`] + [`copy_bundled_to_user`] — copy-and-revise
//!   with the per-file licence gate.
//! * [`create_skill`] / [`patch_skill`] / [`delete_skill`] /
//!   [`restore_skill`] — the write API. Skills are created, patched,
//!   and deleted ONLY through it: atomic temp+rename writes,
//!   provenance-tagged `foreground` vs `background_review`,
//!   read-before-write, patch-first ladder, agent-created skills land
//!   as `proposed`.
//!
//! No learning loop, curator, or evaluator lives here: the write API is
//! the mechanism the Phase 2 loop will use, not the loop itself.

pub mod curator;
pub mod error;
pub mod frontmatter;
pub mod index;
pub mod library;
pub mod write;

pub use error::SkillError;
pub use frontmatter::{
    MAX_DESCRIPTION_CHARS, MAX_SKILL_BODY_CHARS, MAX_SKILL_FILE_BYTES, SkillFile, SkillFrontmatter,
    SkillOrigin, SkillStatus, VersionBump,
};
pub use index::{DEFAULT_L0_BUDGET_CHARS, Index, SkillEntry, SkillIndex, SkillLoadError};
pub use library::{
    BUNDLED_SKILLS_ENV, LicenceVerdict, bundled_library_dir, copy_bundled_to_user,
    copy_bundled_to_user_from, install_bundled_library, licence_check, load_bundled_library,
    load_repo_agents_md, load_user_or_bundled, user_skills_dir,
};
pub use write::{
    Provenance, ProvenanceSource, SkillDraft, SkillPatch, create_skill, delete_skill, patch_skill,
    restore_skill, utc_today, write_atomic,
};

/// Module status string for the skeleton wiring test in `lib.rs`.
///
/// NOTE: the Phase 0 test asserts this contains "TODO". The remaining
/// TODO is real — L0 ranking by usage/outcome from the store (Phase 2,
/// slice 2.x); until the store lands, the budget rank is the
/// deterministic trusted-first/name-order proxy. The coordinator should
/// update that skeleton test at integration to assert the implemented
/// status instead.
pub fn status() -> &'static str {
    "skills implemented (Phase 1.6); TODO(Phase 2): L0 ranking by usage/outcome from the store"
}
