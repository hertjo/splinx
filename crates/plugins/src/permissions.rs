//! What a plug-in may do: the permissions its manifest lists (`permissions`), which the user
//! grants when it is installed, and which the host enforces on every run.
//!
//! Deny by default: a plug-in gets nothing it was not granted. A manifest without `permissions`
//! asks for the document permissions its kind implies ([`Permission::implied`]), what every
//! plug-in of that kind could do before manifests listed them. The host-call permissions
//! (`progress`, `settings`, `cache`) need plug-in API level 2 and are never implied: a manifest
//! lists them, and the user grants them one by one.

use serde::{Deserialize, Serialize};

use crate::{Error, Kind, Result};

/// The plug-in API level this host implements. A manifest's `api` (1 when left out) may be at most
/// this. Level 2 adds permissions, the host calls ([`crate::host`]), importers and menu commands.
pub const API_LEVEL: u32 = 2;

/// Most permissions a manifest may list.
pub const MAX_PERMISSIONS: usize = 16;

/// One thing a plug-in may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Permission {
    /// Read the objects the host hands it: a filter's selected paths, the object a live effect
    /// is drawn on.
    #[serde(rename = "doc.read")]
    DocRead,
    /// Change, add and delete objects (a filter's output), as one undo step.
    #[serde(rename = "doc.write")]
    DocWrite,
    /// Read a file the user opens in its format and make a new document from it (an importer).
    #[serde(rename = "import.read")]
    ImportRead,
    /// Report progress, see Cancel and write log lines (`sx_progress`, `sx_cancelled`, `sx_log`).
    #[serde(rename = "progress")]
    Progress,
    /// Keep settings of its own between runs and sessions (`sx_settings_get`, `sx_settings_set`).
    #[serde(rename = "settings")]
    Settings,
    /// Keep a cache of its own, which the user can clear (`sx_cache_get`, `sx_cache_set`).
    #[serde(rename = "cache")]
    Cache,
}

/// Every permission, in the order prompts list them.
pub const ALL: [Permission; 6] =
    [Permission::DocRead, Permission::DocWrite, Permission::ImportRead, Permission::Progress, Permission::Settings, Permission::Cache];

/// The permissions of the host calls: any kind may list them, none implies them, and each needs
/// API level 2.
pub const HOST: [Permission; 3] = [Permission::Progress, Permission::Settings, Permission::Cache];

impl Permission {
    /// Its name in a manifest and in `plugin.install`'s `grant`.
    pub fn name(self) -> &'static str {
        match self {
            Permission::DocRead => "doc.read",
            Permission::DocWrite => "doc.write",
            Permission::ImportRead => "import.read",
            Permission::Progress => "progress",
            Permission::Settings => "settings",
            Permission::Cache => "cache",
        }
    }

    pub fn parse(name: &str) -> Option<Permission> {
        ALL.into_iter().find(|p| p.name() == name)
    }

    /// What it lets a plug-in do, in plain words.
    pub fn describe(self) -> &'static str {
        match self {
            Permission::DocRead => "Read the objects it is given",
            Permission::DocWrite => "Change, add and delete objects in the document",
            Permission::ImportRead => "Read files you open in its format and make documents from them",
            Permission::Progress => "Show its progress, see Cancel and write log lines",
            Permission::Settings => "Keep settings of its own",
            Permission::Cache => "Keep a cache of its own, which you can clear",
        }
    }

    /// The permissions a manifest of `kind` without `permissions` asks for.
    pub fn implied(kind: Kind) -> &'static [Permission] {
        match kind {
            Kind::Filter => &[Permission::DocRead, Permission::DocWrite],
            Kind::Effect => &[Permission::DocRead],
            Kind::Importer => &[Permission::ImportRead],
        }
    }

    /// The permissions a plug-in of `kind` can't work without: a live effect is always handed its
    /// object, an importer the file being opened. Installing it without them is refused.
    pub fn required(kind: Kind) -> &'static [Permission] {
        match kind {
            Kind::Filter => &[],
            Kind::Effect | Kind::Importer => Permission::implied(kind),
        }
    }

    /// May a manifest of `kind` list it?
    fn applies(self, kind: Kind) -> bool {
        HOST.contains(&self) || Permission::implied(kind).contains(&self)
    }
}

/// Checks the `permissions` a manifest of `kind` at API level `api` lists → them, in [`ALL`]
/// order. An unknown name, one that doesn't apply to the kind, a host permission below API level 2,
/// a duplicate and a list without what the kind needs are errors that name it.
pub(crate) fn validate(kind: Kind, api: u32, names: &[String]) -> Result<Vec<Permission>> {
    if names.len() > MAX_PERMISSIONS {
        return Err(Error::Manifest(format!("at most {MAX_PERMISSIONS} `permissions`")));
    }
    let mut out: Vec<Permission> = Vec::with_capacity(names.len());
    for name in names {
        let shown: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
        let p = Permission::parse(name).ok_or_else(|| Error::Manifest(format!("unknown permission `{shown}`")))?;
        if !p.applies(kind) {
            return Err(Error::Manifest(format!("permission `{shown}` doesn't apply to a plug-in of kind `{}`", kind.name())));
        }
        if HOST.contains(&p) && api < 2 {
            return Err(Error::Manifest(format!("permission `{shown}` needs `\"api\": 2`")));
        }
        if out.contains(&p) {
            return Err(Error::Manifest(format!("permission `{shown}` is listed twice")));
        }
        out.push(p);
    }
    if let Some(missing) = Permission::required(kind).iter().find(|p| !out.contains(p)) {
        return Err(Error::Manifest(format!("a plug-in of kind `{}` needs permission `{}`", kind.name(), missing.name())));
    }
    out.sort();
    Ok(out)
}

/// Parses `grant` names (from `plugin.install` or a saved grant) → the permissions, in [`ALL`]
/// order. Names that are not permissions are errors.
pub fn parse_list(names: &[String]) -> Result<Vec<Permission>> {
    let mut out = vec![];
    for n in names {
        let p = Permission::parse(n).ok_or_else(|| Error::Permission(format!("unknown permission `{}`", n.chars().take(64).collect::<String>())))?;
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn manifests_list_what_their_kind_allows() {
        assert_eq!(validate(Kind::Filter, 1, &names(&["doc.write", "doc.read"])).unwrap(), [Permission::DocRead, Permission::DocWrite]);
        assert_eq!(validate(Kind::Filter, 2, &names(&["progress", "cache"])).unwrap(), [Permission::Progress, Permission::Cache]);
        assert!(validate(Kind::Filter, 1, &names(&["progress"])).is_err(), "host calls need API level 2");
        assert!(validate(Kind::Filter, 2, &names(&["import.read"])).is_err(), "not a filter's");
        assert!(validate(Kind::Effect, 2, &names(&["doc.write", "doc.read"])).is_err(), "an effect draws, it doesn't write");
        assert!(validate(Kind::Effect, 2, &names(&["progress"])).is_err(), "an effect needs doc.read");
        assert!(validate(Kind::Filter, 2, &names(&["doc.read", "doc.read"])).is_err());
        assert!(validate(Kind::Filter, 2, &names(&["network"])).is_err());
        assert_eq!(validate(Kind::Importer, 2, &names(&["import.read", "settings"])).unwrap(), [Permission::ImportRead, Permission::Settings]);
    }
}
