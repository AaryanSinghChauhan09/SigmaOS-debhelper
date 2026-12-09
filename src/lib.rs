#![forbid(unsafe_code)]
//! SigmaOS-debhelper: a debhelper-style `dh_*` sequencer.
//!
//! Parses `debian/rules` (make subset), understands `dh <sequence>`
//! invocations and `override_dh_*` targets, and produces the ordered
//! command plan debhelper would execute — or runs it with `--execute`.
//!
//! Inspired by Debian `debhelper(7)` sequence semantics.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

// ---------- rules parsing (make subset) ----------

#[derive(Debug, Clone)]
pub struct Rule {
    pub target: String,
    pub deps: Vec<String>,
    pub recipe: Vec<String>,
    /// True for pattern rules (`%` in target).
    pub pattern: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RulesFile {
    pub variables: BTreeMap<String, String>,
    pub rules: Vec<Rule>,
    /// Lines that could not be parsed (reported, not fatal).
    pub unsupported: Vec<String>,
}

fn expand_vars(line: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(stripped) = after.strip_prefix('$') {
            out.push('$');
            rest = stripped;
            continue;
        }
        let (name, consumed) = if let Some(a) = after.strip_prefix('(') {
            match a.find(')') {
                Some(e) => (&a[..e], e + 2),
                None => {
                    out.push('$');
                    rest = after;
                    continue;
                }
            }
        } else if let Some(a) = after.strip_prefix('{') {
            match a.find('}') {
                Some(e) => (&a[..e], e + 2),
                None => {
                    out.push('$');
                    rest = after;
                    continue;
                }
            }
        } else {
            // single-char variable $@, $<, etc.
            match after.chars().next() {
                Some(c) => {
                    out.push('$');
                    out.push(c);
                    rest = &after[c.len_utf8()..];
                    continue;
                }
                None => break,
            }
        };
        if let Some(v) = vars.get(name) {
            out.push_str(v);
        } else {
            // Unknown var: keep literal for transparency.
            out.push('$');
            out.push('(');
            out.push_str(name);
            out.push(')');
        }
        rest = &after[consumed..];
    }
    out.push_str(rest);
    out
}

/// Parse debian/rules into rules + variables.
pub fn parse_rules(text: &str) -> RulesFile {
    let mut rf = RulesFile::default();
    let mut pending_target: Option<usize> = None; // index into rules

    for raw in text.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // Recipe line (tab-indented) attaches to pending rule.
        if raw.starts_with('\t') {
            if let Some(idx) = pending_target {
                let cmd = expand_vars(line.trim(), &rf.variables);
                rf.rules[idx].recipe.push(cmd);
            } else {
                rf.unsupported
                    .push(format!("orphan recipe: {}", line.trim()));
            }
            continue;
        }

        pending_target = None;

        // Variable assignment: NAME = value / := / += / ?=
        if let Some(eq) = find_assignment(trimmed) {
            let (name, op, value) = eq;
            let value = expand_vars(value.trim(), &rf.variables);
            match op {
                "=" => {
                    rf.variables.insert(name.to_string(), value);
                }
                ":=" => {
                    rf.variables.insert(name.to_string(), value);
                }
                "+=" => {
                    let e = rf.variables.entry(name.to_string()).or_default();
                    if !e.is_empty() {
                        e.push(' ');
                    }
                    e.push_str(&value);
                }
                "?=" => {
                    rf.variables.entry(name.to_string()).or_insert(value);
                }
                _ => {}
            }
            continue;
        }

        // Rule: target: deps  (deps optional; may span — we take same line)
        if let Some(colon) = rule_colon(trimmed) {
            let target = trimmed[..colon].trim().to_string();
            let deps_str = trimmed[colon + 1..].trim();
            // strip inline comment in deps
            let deps_str = deps_str.split('#').next().unwrap_or("").trim();
            let deps: Vec<String> = deps_str.split_whitespace().map(str::to_string).collect();
            let pattern = target.contains('%');
            rf.rules.push(Rule {
                target,
                deps,
                recipe: Vec::new(),
                pattern,
            });
            pending_target = Some(rf.rules.len() - 1);
            continue;
        }

        // Directives we tolerate silently.
        if trimmed.starts_with('.')
            || trimmed.starts_with("ifeq")
            || trimmed.starts_with("ifneq")
            || trimmed.starts_with("ifdef")
            || trimmed.starts_with("ifndef")
            || trimmed.starts_with("else")
            || trimmed.starts_with("endif")
            || trimmed.starts_with("vpath")
            || trimmed.starts_with("export")
            || trimmed.starts_with("unexport")
            || trimmed.starts_with("include")
        {
            // Conditional blocks: we don't evaluate; record for honesty.
            if trimmed.starts_with("if") || trimmed == "else" || trimmed.starts_with("endif") {
                rf.unsupported
                    .push(format!("conditional ignored: {}", trimmed));
            }
            continue;
        }

        rf.unsupported.push(format!("unparsed line: {}", trimmed));
    }
    rf
}

fn find_assignment(line: &str) -> Option<(&str, &str, &str)> {
    // NAME<spaces><op><value> where op in = := += ?= !=
    for op in [":=", "+=", "?=", "!=", "="] {
        if let Some(i) = line.find(op) {
            let name = line[..i].trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
                && !name.contains(' ')
            {
                return Some((name, op, &line[i + op.len()..]));
            }
        }
    }
    None
}

fn rule_colon(line: &str) -> Option<usize> {
    // A colon that ends the target portion; skip := inside (handled earlier)
    // and colons inside variable refs are rare in targets.
    line.find(':').filter(|&i| {
        // not part of '::' immediate? keep simple — first colon wins for
        // normal rules; assignment already filtered.
        i > 0
    })
}

// ---------- debhelper sequences ----------

// Steps executed for each debhelper sequence, in order — the canonical
// spine from Debian's `Debian::Debhelper::Sequence::root_sequence`
// (compat 13/14) plus the `elf_tools` addon insertions. Each `dh_*`
// command self-determines applicability (dh_* tools exit 0 when not
// relevant). Verified against libdebhelper-perl 13.14.1ubuntu5.

/// @bd — build sequence (runs for build, and as a rules-target dep of
/// install/binary). `autoreconf` is inserted by the autoreconf addon
/// (default since compat 10) after dh_update_autotools_config.
const BUILD_STEPS: &[&str] = &[
    "testdir",
    "update_autotools_config",
    "autoreconf",
    "auto_configure",
    "auto_build",
    "auto_test",
];

/// build-stamp addon (default since compat 10): appended to the build
/// sequences. Not a dh_* command — a make builtin creating
/// debian/debhelper-build-stamp.
const BUILD_STAMP_STEP: &str = "create-stamp debian/debhelper-build-stamp";

/// @i — install sequence body (after the build rules-target dep),
/// compat-gated entries marked. Verified against
/// Debian::Debhelper::Sequence::root_sequence (debhelper 13.14.1).
const INSTALL_STEPS: &[&str] = &[
    "testroot",
    "prep",
    "installdirs",
    "auto_install",
    "install",
    "installdocs",
    "installchangelogs",
    "installexamples",
    "installman",
    "installcatalogs",
    "installcron",
    "installdebconf",
    "installemacsen",
    "installifupdown",
    "installinfo",
    "installinit",
    // compat gates handled in install_body_for:
    //   installsysusers >= 14, installtmpfiles >= 13,
    //   installsystemd >= 11, installsystemduser >= 12,
    //   installinitramfs >= 12
    "__sysusers__",
    "__tmpfiles__",
    "__systemd__",
    "__systemduser__",
    "installmenu",
    "installmime",
    "installmodules",
    "installlogcheck",
    "installlogrotate",
    "installpam",
    "installppp",
    "installudev",
    "installgsettings",
    "__initramfs__",
    // dh_installalternatives position A (compat <= 13): after
    // dh_installgsettings. At compat >= 14 it moves after dh_link.
    "__alternatives_a__",
    "bugfiles",
    "ucf",
    "lintian",
    "icons",
    "perl",
    "usrlocal",
    "link",
    // (position B for dh_installalternatives at compat >= 14)
    "installwm",
    "installxfonts",
    "strip_nondeterminism",
    "compress",
    "fixperms",
    "missing",
];

/// elf_tools addon (auto-injected for arch packages): dh_dwz before
/// dh_strip when compat >= 12, then strip, makeshlibs, shlibdeps.
const ELF_STEPS: &[&str] = &["strip", "makeshlibs", "shlibdeps"];
const DWZ_STEP: &str = "dwz";

/// @b — binary sequence tail (after the install rules-target dep).
const BINARY_STEPS: &[&str] = &["installdeb", "gencontrol", "md5sums", "builddeb"];

/// Commands restricted to architecture-dependent packages
/// (sequence-limitation = arch-only in real debhelper).
const ARCH_ONLY: &[&str] = &[
    "strip",
    "strip_nondeterminism",
    "dwz",
    "makeshlibs",
    "shlibdeps",
];

fn dh_names(steps: &[&str]) -> Vec<String> {
    steps.iter().map(|s| format!("dh_{s}")).collect()
}

/// Install sequence body for a given debhelper compat level (10-14).
/// Compat gates follow root_sequence.pm exactly:
///   sysusers >= 14, tmpfiles >= 13, systemd >= 11, systemduser >= 12,
///   initramfs >= 12, alternatives position A <= 13 / B >= 14.
fn install_body_for(compat: u32) -> Vec<String> {
    // (marker, minimum compat level) for gated steps
    const GATES: &[(&str, &str, u32)] = &[
        ("__sysusers__", "installsysusers", 14),
        ("__tmpfiles__", "installtmpfiles", 13),
        ("__systemd__", "installsystemd", 11),
        ("__systemduser__", "installsystemduser", 12),
        ("__initramfs__", "installinitramfs", 12),
    ];
    let mut v = Vec::new();
    for step in INSTALL_STEPS {
        if let Some((_, real, min)) = GATES.iter().find(|(m, _, _)| m == step) {
            if compat < *min {
                continue;
            }
            v.push(format!("dh_{real}"));
            continue;
        }
        if *step == "__alternatives_a__" {
            if compat <= 13 {
                v.push("dh_installalternatives".into());
            }
            continue;
        }
        v.push(format!("dh_{step}"));
    }
    if compat >= 14 {
        // compat >= 14: sysusers (already gated in) plus
        // dh_installalternatives moves to after dh_link.
        let pos_link = v.iter().position(|c| c == "dh_link").unwrap() + 1;
        v.insert(pos_link, "dh_installalternatives".into());
    }
    // elf_tools: dwz before strip for compat >= 12
    if compat >= 12 {
        let pos = v.iter().position(|c| c == "dh_missing").unwrap() + 1;
        v.insert(pos, format!("dh_{DWZ_STEP}"));
    }
    v.extend(dh_names(ELF_STEPS));
    v
}

fn filtered(body: &[String], arch: bool) -> Vec<String> {
    if arch {
        return body.to_vec();
    }
    body.iter()
        .filter(|c| {
            let bare = c.strip_prefix("dh_").unwrap_or(c);
            !ARCH_ONLY.contains(&bare)
        })
        .cloned()
        .collect()
}

/// Build-sequence commands for a compat level: the @bd spine plus the
/// autoreconf insertion (compat >= 10) and the build-stamp trailer.
fn build_steps_for(compat: u32) -> Vec<String> {
    let mut v = Vec::new();
    for step in BUILD_STEPS {
        // autoreconf only exists for compat >= 10
        if *step == "autoreconf" && compat < 10 {
            continue;
        }
        v.push(format!("dh_{step}"));
    }
    if compat >= 10 {
        v.push(BUILD_STAMP_STEP.to_string());
    }
    v
}

fn clean_steps_for(compat: u32) -> Vec<String> {
    // @bd_minimal + dh_auto_clean + dh_clean, with the autoreconf
    // addon's dh_autoreconf_clean inserted before dh_clean (compat>=10).
    let mut v = vec!["dh_testdir".to_string(), "dh_auto_clean".to_string()];
    if compat >= 10 {
        v.push("dh_autoreconf_clean".to_string());
    }
    v.push("dh_clean".to_string());
    v
}

/// Steps executed for each debhelper sequence at compat level 13
/// (the canonical modern default). Compat-gated entries follow
/// root_sequence.pm / elf_tools.pm / SequencerUtil.pm exactly.
pub fn sequence(name: &str) -> Option<Vec<String>> {
    sequence_compat(name, 13)
}

/// Steps executed for each debhelper sequence at the given compat
/// level (10-14). `binary` expands to its arch/indep passes;
/// `-indep` variants drop arch-only commands, matching dh's
/// package-type filtering.
pub fn sequence_compat(name: &str, compat: u32) -> Option<Vec<String>> {
    let build = build_steps_for(compat);
    let install_arch = install_body_for(compat);
    let install_indep = filtered(&install_arch, false);
    match name {
        "build" | "build-arch" | "build-indep" => Some(build.clone()),
        "clean" => Some(clean_steps_for(compat)),
        "install" | "install-arch" => {
            let mut v = build.clone();
            v.extend(install_arch);
            Some(v)
        }
        "install-indep" => {
            let mut v = build.clone();
            v.extend(install_indep);
            Some(v)
        }
        "binary" => Some(vec!["binary-arch".into(), "binary-indep".into()]),
        "binary-arch" => {
            let mut v = build;
            v.extend(install_arch);
            v.extend(dh_names(BINARY_STEPS));
            Some(v)
        }
        "binary-indep" => {
            let mut v = build_steps_for(compat);
            v.extend(install_indep);
            v.extend(dh_names(BINARY_STEPS));
            Some(v)
        }
        _ => None,
    }
}

// ---------- plan generation ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A `dh_*` command to run.
    Dh(String),
    /// An override target to invoke instead (make -f debian/rules X).
    Override(String),
    /// Any other shell command from the recipe.
    Command(String),
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dh(c) => write!(f, "{}", c),
            Self::Override(t) => write!(f, "make -f debian/rules {}", t),
            Self::Command(c) => write!(f, "{}", c),
        }
    }
}

pub struct Sequencer<'a> {
    rules: &'a RulesFile,
}

impl<'a> Sequencer<'a> {
    pub fn new(rules: &'a RulesFile) -> Self {
        Self { rules }
    }

    fn find_rule(&self, target: &str) -> Option<&Rule> {
        self.rules.rules.iter().find(|r| r.target == target)
    }

    /// Exact match, else the catch-all pattern rule `%:` used by nearly
    /// every real debian/rules (`%:\n\tdh $@`).
    fn rule_for(&self, target: &str) -> Option<&Rule> {
        self.find_rule(target).or_else(|| {
            self.rules
                .rules
                .iter()
                .find(|r| r.pattern && r.target == "%")
        })
    }

    fn has_override(&self, dh_cmd: &str) -> bool {
        // dh_foo_bar -> override_dh_foo_bar
        let name = dh_cmd.strip_prefix("dh_").unwrap_or(dh_cmd);
        self.find_rule(&format!("override_{}", dh_cmd)).is_some()
            || self.find_rule(&format!("override_dh_{}", name)).is_some()
    }

    /// Expand a recipe's `dh` invocations into ordered steps for `target`.
    /// Returns (steps, warnings).
    pub fn plan_target(&self, target: &str) -> (Vec<Step>, Vec<String>) {
        let mut steps = Vec::new();
        let mut warnings = Vec::new();
        let mut seen_dh: BTreeSet<String> = BTreeSet::new();
        self.plan_inner(target, &mut steps, &mut warnings, &mut seen_dh, 0);
        (steps, warnings)
    }

    fn plan_inner(
        &self,
        target: &str,
        steps: &mut Vec<Step>,
        warnings: &mut Vec<String>,
        seen_dh: &mut BTreeSet<String>,
        depth: usize,
    ) {
        if depth > 8 {
            warnings.push(format!("dependency depth exceeded at '{}'", target));
            return;
        }
        let Some(rule) = self.rule_for(target) else {
            warnings.push(format!("no rule for target '{}'", target));
            return;
        };
        for cmd in &rule.recipe {
            self.expand_command(cmd, steps, warnings, seen_dh, target);
        }
        // Rules like `binary: binary-arch binary-indep` carry their work in
        // dependencies; expand dep targets that are themselves known
        // sequences or rules (cycle-guarded by depth limit).
        if steps.is_empty() && !rule.deps.is_empty() {
            for dep in &rule.deps {
                if sequence(dep).is_some() || self.rule_for(dep).is_some() {
                    self.plan_inner(dep, steps, warnings, seen_dh, depth + 1);
                }
            }
        }
    }

    fn expand_command(
        &self,
        cmd: &str,
        steps: &mut Vec<Step>,
        warnings: &mut Vec<String>,
        seen_dh: &mut BTreeSet<String>,
        ctx: &str,
    ) {
        // Split shell line on && / ; for multiple invocations.
        for part in cmd.split("&&").flat_map(|s| s.split(';')) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            // `dh $@` / `dh binary` / `dh binary-arch` / `dh dh_auto_install ...`
            if part == "dh $@" || part == "dh" {
                // `dh` alone or `dh $@`: sequence of the enclosing target.
                self.expand_sequence(ctx, steps, warnings, seen_dh);
                continue;
            }
            if let Some(rest) = part.strip_prefix("dh ") {
                let args: Vec<&str> = rest.split_whitespace().collect();
                if args.is_empty() {
                    continue;
                }
                // Each arg is either a sequence name or explicit dh_* cmd.
                for arg in args {
                    if arg.starts_with("dh_") {
                        self.push_dh(arg, steps, seen_dh);
                    } else if sequence(arg).is_some() {
                        self.expand_sequence(arg, steps, warnings, seen_dh);
                    } else {
                        // Could be a make variable we couldn't expand.
                        warnings.push(format!("unknown dh arg '{}' in '{}'", arg, part));
                    }
                }
                continue;
            }
            // Non-dh commands pass through verbatim.
            steps.push(Step::Command(part.to_string()));
        }
    }

    fn expand_sequence(
        &self,
        seq: &str,
        steps: &mut Vec<Step>,
        warnings: &mut Vec<String>,
        seen_dh: &mut BTreeSet<String>,
    ) {
        match sequence(seq) {
            Some(cmds) => {
                for c in cmds {
                    // Nested sequences (binary -> binary-arch+indep).
                    if sequence(&c).is_some() && !c.starts_with("dh_") {
                        self.expand_sequence(&c, steps, warnings, seen_dh);
                    } else {
                        self.push_dh(&c, steps, seen_dh);
                    }
                }
            }
            None => warnings.push(format!("unknown sequence '{}'", seq)),
        }
    }

    fn push_dh(&self, cmd: &str, steps: &mut Vec<Step>, seen_dh: &mut BTreeSet<String>) {
        let _ = seen_dh;
        // Non-dh_* sequence entries (e.g. the build-stamp addon's
        // `create-stamp ...` make builtin) are plain commands.
        if !cmd.starts_with("dh_") {
            steps.push(Step::Command(cmd.to_string()));
            return;
        }
        if self.has_override(cmd) {
            let name = cmd.strip_prefix("dh_").unwrap_or(cmd);
            let target = format!("override_dh_{}", name);
            if self.find_rule(&target).is_some() {
                steps.push(Step::Override(target));
                return;
            }
        }
        steps.push(Step::Dh(cmd.to_string()));
    }
}

/// Convenience: parse file and plan a target.
pub fn plan_file(path: &Path, target: &str) -> Result<(Vec<Step>, Vec<String>, RulesFile), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let rf = parse_rules(&text);
    let sq = Sequencer::new(&rf);
    let (steps, warnings) = sq.plan_target(target);
    Ok((steps, warnings, rf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrange_rules_act_parse_assert_vars_and_rules() {
        let text = "#!/usr/bin/make -f\nPKG = foo\n\nbuild:\n\tdh $@\n\noverride_dh_auto_install:\n\tcp -r x y\n";
        let rf = parse_rules(text);
        assert_eq!(rf.variables.get("PKG").map(String::as_str), Some("foo"));
        assert_eq!(rf.rules.len(), 2);
        assert_eq!(rf.rules[0].recipe, vec!["dh $@".to_string()]);
    }

    #[test]
    fn arrange_dh_dollar_act_plan_build_assert_sequence() {
        let text = "build:\n\tdh $@\n";
        let rf = parse_rules(text);
        let sq = Sequencer::new(&rf);
        let (steps, _) = sq.plan_target("build");
        let names: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
        assert!(names.contains(&"dh_testdir".to_string()));
        assert!(names.contains(&"dh_auto_configure".to_string()));
        assert!(names.contains(&"dh_auto_build".to_string()));
        assert!(names.contains(&"dh_auto_test".to_string()));
    }

    #[test]
    fn arrange_binary_act_plan_assert_arch_indep() {
        let text = "binary:\n\tdh $@\n";
        let rf = parse_rules(text);
        let sq = Sequencer::new(&rf);
        let (steps, _) = sq.plan_target("binary");
        let names: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
        assert!(names.contains(&"dh_strip".to_string())); // arch only
        assert_eq!(
            names.iter().filter(|n| *n == "dh_builddeb").count(),
            2,
            "builddeb once per arch+indep"
        );
    }

    #[test]
    fn arrange_override_act_plan_assert_override_step() {
        let text = "binary-arch:\n\tdh $@\n\noverride_dh_strip:\n\tchmod +x foo\n";
        let rf = parse_rules(text);
        let sq = Sequencer::new(&rf);
        let (steps, _) = sq.plan_target("binary-arch");
        assert!(steps
            .iter()
            .any(|s| matches!(s, Step::Override(t) if t == "override_dh_strip")));
        assert!(!steps.iter().any(|s| s.to_string() == "dh_strip"));
    }
}

#[cfg(test)]
mod dep_tests {
    use super::*;

    #[test]
    fn binary_arch_sequence_matches_real_dh_compat13() {
        // Verbatim `dh binary-arch --no-act` output from debhelper
        // 13.14.1ubuntu5 on a compat-13 amd64-only package (flags like
        // `-a`/`--destdir=` stripped; `debian/rules` deps steps aside).
        let real: Vec<&str> = vec![
            "dh_testdir",
            "dh_update_autotools_config",
            "dh_autoreconf",
            "dh_auto_configure",
            "dh_auto_build",
            "dh_auto_test",
            "create-stamp debian/debhelper-build-stamp",
            "dh_testroot",
            "dh_prep",
            "dh_installdirs",
            "dh_auto_install",
            "dh_install",
            "dh_installdocs",
            "dh_installchangelogs",
            "dh_installexamples",
            "dh_installman",
            "dh_installcatalogs",
            "dh_installcron",
            "dh_installdebconf",
            "dh_installemacsen",
            "dh_installifupdown",
            "dh_installinfo",
            "dh_installinit",
            "dh_installtmpfiles",
            "dh_installsystemd",
            "dh_installsystemduser",
            "dh_installmenu",
            "dh_installmime",
            "dh_installmodules",
            "dh_installlogcheck",
            "dh_installlogrotate",
            "dh_installpam",
            "dh_installppp",
            "dh_installudev",
            "dh_installgsettings",
            "dh_installinitramfs",
            "dh_installalternatives",
            "dh_bugfiles",
            "dh_ucf",
            "dh_lintian",
            "dh_icons",
            "dh_perl",
            "dh_usrlocal",
            "dh_link",
            "dh_installwm",
            "dh_installxfonts",
            "dh_strip_nondeterminism",
            "dh_compress",
            "dh_fixperms",
            "dh_missing",
            "dh_dwz",
            "dh_strip",
            "dh_makeshlibs",
            "dh_shlibdeps",
            "dh_installdeb",
            "dh_gencontrol",
            "dh_md5sums",
            "dh_builddeb",
        ];
        assert_eq!(sequence("binary-arch").unwrap(), real);
    }

    #[test]
    fn compat14_gates_sysusers_and_alternatives_position() {
        let s13 = sequence_compat("binary-arch", 13).unwrap();
        let s14 = sequence_compat("binary-arch", 14).unwrap();
        // compat 13: no sysusers, alternatives after installgsettings
        assert!(!s13.contains(&"dh_installsysusers".to_string()));
        let i_gs = s13.iter().position(|c| c == "dh_installgsettings").unwrap();
        let i_alt = s13
            .iter()
            .position(|c| c == "dh_installalternatives")
            .unwrap();
        let i_link = s13.iter().position(|c| c == "dh_link").unwrap();
        assert!(i_gs < i_alt && i_alt < i_link);
        // compat 14: sysusers present, alternatives after dh_link
        assert!(s14.contains(&"dh_installsysusers".to_string()));
        let i_alt14 = s14
            .iter()
            .position(|c| c == "dh_installalternatives")
            .unwrap();
        let i_link14 = s14.iter().position(|c| c == "dh_link").unwrap();
        assert!(i_link14 < i_alt14);
        let i_init = s14.iter().position(|c| c == "dh_installinit").unwrap();
        let i_su = s14.iter().position(|c| c == "dh_installsysusers").unwrap();
        assert!(i_init < i_su);
    }

    #[test]
    fn compat11_gates_follow_root_sequence() {
        let s = sequence_compat("build", 11).unwrap();
        assert!(s.contains(&"dh_autoreconf".to_string())); // autoreconf >= 10
        assert!(s.contains(&"create-stamp debian/debhelper-build-stamp".to_string()));
        let i = sequence_compat("install", 11).unwrap();
        assert!(!i.contains(&"dh_dwz".to_string())); // dwz needs compat >= 12
        assert!(!i.contains(&"dh_installinitramfs".to_string())); // >= 12
        assert!(!i.contains(&"dh_installtmpfiles".to_string())); // >= 13
        assert!(!i.contains(&"dh_installsystemduser".to_string())); // >= 12
        assert!(i.contains(&"dh_installsystemd".to_string())); // >= 11
                                                               // compat 10 uses the systemd addon instead of dh_installsystemd
        let i10 = sequence_compat("install", 10).unwrap();
        assert!(!i10.contains(&"dh_installsystemd".to_string()));
        assert!(!i10.contains(&"dh_dwz".to_string()));
    }

    #[test]
    fn clean_sequence_has_autoreconf_clean_before_clean() {
        let s = sequence("clean").unwrap();
        assert_eq!(
            s,
            vec![
                "dh_testdir",
                "dh_auto_clean",
                "dh_autoreconf_clean",
                "dh_clean"
            ]
        );
    }

    #[test]
    fn arrange_dep_rule_act_plan_assert_expansion() {
        // binary with empty recipe + deps on arch/indep sequences.
        let text = "binary: binary-arch binary-indep\n\nbinary-arch:\n\tdh binary-arch\n\nbinary-indep:\n\tdh binary-indep\n";
        let rf = parse_rules(text);
        let sq = Sequencer::new(&rf);
        let (steps, w) = sq.plan_target("binary");
        assert!(w.is_empty(), "warnings: {w:?}");
        let names: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
        assert!(names.contains(&"dh_strip".to_string()));
        assert_eq!(names.iter().filter(|n| *n == "dh_builddeb").count(), 2);
    }
}
