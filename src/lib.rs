// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-package — SigmaOS package component SigmaOS-native component
//!
//! SigmaOS PKGBUILD model: validated metadata, source+checksum pairs, deterministic render.
//! Principles: single responsibility, fail-fast, defensive programming,
//! component isolation, stable API, deterministic tests.

#![forbid(unsafe_code)]

pub mod pacman;

use std::collections::BTreeMap;
use std::fmt;

/// Errors for `PkgbuildError` operations. Fail-fast: invalid input is rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PkgbuildError {
    /// Required PKGBUILD field must not be empty
    EmptyField(String),
    /// Package name violates pacman naming rules
    BadName(String),
    /// pkgrel must be a positive integer
    BadPkgrel(String),
    /// Unsupported target architecture
    BadArch(String),
    /// Source URL already listed
    DuplicateSource(String),
    /// sha256 array length differs from source count
    ChecksumMismatch,
}

impl fmt::Display for PkgbuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(x) => write!(f, "required pkgbuild field must not be empty: {x}"),
            Self::BadName(x) => write!(f, "package name violates pacman naming rules: {x}"),
            Self::BadPkgrel(x) => write!(f, "pkgrel must be a positive integer: {x}"),
            Self::BadArch(x) => write!(f, "unsupported target architecture: {x}"),
            Self::DuplicateSource(x) => write!(f, "source url already listed: {x}"),
            Self::ChecksumMismatch => write!(f, "sha256 array length differs from source count"),
        }
    }
}

impl std::error::Error for PkgbuildError {}

/// Arch-supported target architectures (subset of `pacman`'s arch array).
pub const ARCHES: &[&str] = &["x86_64", "any", "aarch64", "armv7h", "i686"];

/// A PKGBUILD package definition (SigmaOS packaging metadata).
#[derive(Debug, Default)]
pub struct Pkgbuild {
    name: String,
    pkgver: String,
    pkgrel: u32,
    arch: Vec<String>,
    depends: Vec<String>,
    makedepends: Vec<String>,
    sources: Vec<(String, String)>,
    env: BTreeMap<String, String>,
}

impl Pkgbuild {
    /// Empty package definition.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set package name; validated against pacman rules `[a-z0-9@._+-]`.
    pub fn name(mut self, v: impl Into<String>) -> Result<Self, PkgbuildError> {
        let v = v.into();
        let ok = !v.is_empty()
            && v.chars().all(|c| {
                c.is_ascii_lowercase()
                    || c.is_ascii_digit()
                    || matches!(c, '@' | '.' | '_' | '+' | '-')
            });
        if !ok {
            return Err(PkgbuildError::BadName(v));
        }
        self.name = v;
        Ok(self)
    }

    /// Set upstream version; must not be empty or contain '-'.
    pub fn pkgver(mut self, v: impl Into<String>) -> Result<Self, PkgbuildError> {
        let v = v.into();
        if v.is_empty() || v.contains('-') {
            return Err(PkgbuildError::EmptyField("pkgver".into()));
        }
        self.pkgver = v;
        Ok(self)
    }

    /// Set package release; must be >= 1.
    pub fn pkgrel(mut self, v: u32) -> Result<Self, PkgbuildError> {
        if v == 0 {
            return Err(PkgbuildError::BadPkgrel(v.to_string()));
        }
        self.pkgrel = v;
        Ok(self)
    }

    /// Add a target architecture; must be in [`ARCHES`].
    pub fn arch(mut self, v: impl Into<String>) -> Result<Self, PkgbuildError> {
        let v = v.into();
        if !ARCHES.contains(&v.as_str()) {
            return Err(PkgbuildError::BadArch(v));
        }
        if !self.arch.contains(&v) {
            self.arch.push(v);
        }
        Ok(self)
    }

    /// Add a runtime dependency.
    pub fn depends(mut self, v: impl Into<String>) -> Self {
        self.depends.push(v.into());
        self
    }

    /// Add a build-time dependency.
    pub fn makedepends(mut self, v: impl Into<String>) -> Self {
        self.makedepends.push(v.into());
        self
    }

    /// Add a `source = url` + `sha256sums` pair; rejects duplicate URLs.
    pub fn source(
        mut self,
        url: impl Into<String>,
        sha256: impl Into<String>,
    ) -> Result<Self, PkgbuildError> {
        let url = url.into();
        if self.sources.iter().any(|(u, _)| u == &url) {
            return Err(PkgbuildError::DuplicateSource(url));
        }
        self.sources.push((url, sha256.into()));
        Ok(self)
    }

    /// Set a PKGBUILD `prepare()`/environment variable.
    pub fn env(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }

    /// Validate all required fields are present.
    pub fn validate(&self) -> Result<(), PkgbuildError> {
        for (field, val) in [("name", &self.name), ("pkgver", &self.pkgver)] {
            if val.is_empty() {
                return Err(PkgbuildError::EmptyField(field.into()));
            }
        }
        if self.pkgrel == 0 {
            return Err(PkgbuildError::BadPkgrel(self.pkgrel.to_string()));
        }
        if self.arch.is_empty() {
            return Err(PkgbuildError::EmptyField("arch".into()));
        }
        for a in &self.arch {
            if !ARCHES.contains(&a.as_str()) {
                return Err(PkgbuildError::BadArch(a.clone()));
            }
        }
        Ok(())
    }

    /// Render deterministic PKGBUILD text (sorted env, fixed field order).
    pub fn render(&self) -> Result<String, PkgbuildError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str("# Maintainer: SigmaOS <sigmaos@localhost>\n");
        out.push_str(&format!("pkgname={}\n", self.name));
        out.push_str(&format!("pkgver={}\n", self.pkgver));
        out.push_str(&format!("pkgrel={}\n", self.pkgrel));
        let arch = self.arch.join(" ");
        out.push_str(&format!("arch=({})\n", arch));
        if !self.depends.is_empty() {
            out.push_str(&format!(
                "depends=({})\n",
                self.depends
                    .iter()
                    .map(|d| format!("\"{}\"", d))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        if !self.makedepends.is_empty() {
            out.push_str(&format!(
                "makedepends=({})\n",
                self.makedepends
                    .iter()
                    .map(|d| format!("\"{}\"", d))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        let urls = self
            .sources
            .iter()
            .map(|(u, _)| format!("\"{}\"", u))
            .collect::<Vec<_>>()
            .join(" ");
        let sums = self
            .sources
            .iter()
            .map(|(_, s)| format!("\"{}\"", s))
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!("source=({})\n", urls));
        out.push_str(&format!("sha256sums=({})\n", sums));
        for (k, v) in &self.env {
            out.push_str(&format!("export {k}=\"{v}\"\n"));
        }
        Ok(out)
    }

    /// Runtime dependencies.
    pub fn deps(&self) -> &[String] {
        &self.depends
    }

    /// Build-time dependencies.
    pub fn build_deps(&self) -> &[String] {
        &self.makedepends
    }

    /// `(url, sha256)` source pairs.
    pub fn sources(&self) -> &[(String, String)] {
        &self.sources
    }

    /// Target architectures.
    pub fn arches(&self) -> &[String] {
        &self.arch
    }

    /// Parse PKGBUILD text: simple `key=value`, `key=(...)`, and
    /// `export K="V"` assignments; functions and other bash are ignored.
    /// Line continuations are joined first.
    pub fn parse(text: &str) -> Result<Self, PkgbuildError> {
        let logical = text.replace("\\\n", " ");
        let mut name = String::new();
        let mut pkgver = String::new();
        let mut pkgrel = 1u32;
        let mut arch = Vec::new();
        let mut depends = Vec::new();
        let mut makedepends = Vec::new();
        let mut urls = Vec::new();
        let mut sums = Vec::new();
        let mut env = BTreeMap::new();

        for raw in logical.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("export ") {
                if let Some((k, v)) = rest.split_once('=') {
                    env.insert(k.trim().to_string(), unquote(v.trim()));
                }
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "pkgname" => {
                    // Split packages use pkgname=(a b); take the primary.
                    name = parse_array(val)
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| unquote(val));
                }
                "pkgver" => pkgver = unquote(val),
                "pkgrel" => {
                    pkgrel = unquote(val)
                        .parse::<u32>()
                        .map_err(|_| PkgbuildError::BadPkgrel(val.to_string()))?;
                }
                "arch" => arch = parse_array(val),
                "depends" => depends = parse_array(val),
                "makedepends" => makedepends = parse_array(val),
                "source" => urls = parse_array(val),
                "sha256sums" => sums = parse_array(val),
                _ => {}
            }
        }

        if !sums.is_empty() && sums.len() != urls.len() {
            return Err(PkgbuildError::ChecksumMismatch);
        }
        let mut pkg = Pkgbuild::new().name(name)?.pkgver(pkgver)?.pkgrel(pkgrel)?;
        for a in arch {
            pkg = pkg.arch(a)?;
        }
        for d in depends {
            pkg = pkg.depends(d);
        }
        for d in makedepends {
            pkg = pkg.makedepends(d);
        }
        for (i, u) in urls.into_iter().enumerate() {
            let sum = sums.get(i).cloned().unwrap_or_default();
            pkg = pkg.source(u, sum)?;
        }
        for (k, v) in env {
            pkg = pkg.env(k, v);
        }
        pkg.validate()?;
        Ok(pkg)
    }
}

/// Strip one layer of matching quotes.
fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// Parse a `(a b "c d")` array literal into items.
fn parse_array(val: &str) -> Vec<String> {
    let v = val.trim();
    let inner = v
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(v);
    // Split on whitespace outside quotes.
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in inner.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    items.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        items.push(cur);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> Result<Pkgbuild, PkgbuildError> {
        Ok(Pkgbuild::new()
            .name("hello-world")?
            .pkgver("1.0.0")?
            .pkgrel(1)?
            .arch("x86_64")?
            .arch("any")?
            .depends("bash")
            .source("https://example.com/a.tar.gz", "deadbeef")?
            .env("CFLAGS", "-O2"))
    }

    #[test]
    fn renders_valid_pkgbuild() {
        let text = build().unwrap().render().unwrap();
        assert!(text.contains("pkgname=hello-world"));
        assert!(text.contains("pkgver=1.0.0"));
        assert!(text.contains("arch=(x86_64 any)"));
        assert!(text.contains("sha256sums=(\"deadbeef\")"));
        assert!(text.contains("export CFLAGS=\"-O2\""));
    }

    #[test]
    fn bad_name_fails() {
        assert!(matches!(
            Pkgbuild::new().name("Bad Name!"),
            Err(PkgbuildError::BadName(_))
        ));
        assert!(Pkgbuild::new().name("ok-name_1").is_ok());
    }

    #[test]
    fn pkgrel_zero_fails() {
        assert!(matches!(
            Pkgbuild::new().pkgrel(0),
            Err(PkgbuildError::BadPkgrel(_))
        ));
    }

    #[test]
    fn unknown_arch_fails() {
        assert!(matches!(
            Pkgbuild::new().arch("mips"),
            Err(PkgbuildError::BadArch(_))
        ));
    }

    #[test]
    fn duplicate_source_fails() {
        let p = build().unwrap();
        assert!(matches!(
            p.source("https://example.com/a.tar.gz", "x"),
            Err(PkgbuildError::DuplicateSource(_))
        ));
    }

    #[test]
    fn render_requires_required_fields() {
        assert!(matches!(
            Pkgbuild::new().render(),
            Err(PkgbuildError::EmptyField(_))
        ));
    }
}

/// Backwards-compatible component handle (kept for existing callers/tests).
#[derive(Debug, Default)]
pub struct Component {
    name: &'static str,
}

impl Component {
    /// Create the component handle.
    pub fn new() -> Self {
        Self {
            name: "SigmaOS Component",
        }
    }

    /// Component name.
    pub fn name(&self) -> &'static str {
        self.name
    }
}
