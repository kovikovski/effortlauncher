//! Правила из описания версии: «эта библиотека — только для Windows», «этот аргумент —
//! только в демо-режиме». Правила проверяются для всех трёх ОС, а не только для той,
//! на которой идёт разработка.
//!
//! Как Mojang их читает: если правил нет — разрешено. Если есть — по умолчанию запрещено,
//! правила идут по порядку, и последнее подошедшее решает.

use std::collections::HashMap;

use super::meta::{OsRule, Rule, RuleAction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    Osx,
}

impl Os {
    /// Имя ОС так, как оно пишется в описаниях версий.
    pub fn name(self) -> &'static str {
        match self {
            Os::Linux => "linux",
            Os::Windows => "windows",
            Os::Osx => "osx",
        }
    }

    pub fn classpath_separator(self) -> &'static str {
        match self {
            Os::Windows => ";",
            Os::Linux | Os::Osx => ":",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Arm64,
}

impl Arch {
    fn matches(self, name: &str) -> bool {
        match name {
            "x86" | "i386" => self == Arch::X86,
            "x86_64" | "amd64" | "x64" => self == Arch::X86_64,
            "arm64" | "aarch64" => self == Arch::Arm64,
            _ => false,
        }
    }

    /// Разрядность для плейсхолдера `${arch}` в именах старых нативных библиотек.
    pub fn bits(self) -> &'static str {
        match self {
            Arch::X86 => "32",
            Arch::X86_64 | Arch::Arm64 => "64",
        }
    }
}

/// Всё, от чего зависят правила: система и включённые «фичи» запуска.
#[derive(Debug, Clone)]
pub struct Env {
    pub os: Os,
    pub arch: Arch,
    pub os_version: String,
    pub features: HashMap<String, bool>,
}

impl Env {
    /// Система, на которой запущен лаунчер.
    pub fn current() -> Self {
        let os = if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Osx
        } else {
            Os::Linux
        };
        let arch = if cfg!(target_arch = "x86") {
            Arch::X86
        } else if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::X86_64
        };
        Self {
            os,
            arch,
            os_version: os_info::get().version().to_string(),
            features: HashMap::new(),
        }
    }

    pub fn with_feature(mut self, name: &str, enabled: bool) -> Self {
        self.features.insert(name.to_string(), enabled);
        self
    }

    pub fn allows(&self, rules: Option<&[Rule]>) -> bool {
        let Some(rules) = rules else {
            return true;
        };
        let mut allowed = false;
        for rule in rules {
            if self.matches(rule) {
                allowed = rule.action == RuleAction::Allow;
            }
        }
        allowed
    }

    fn matches(&self, rule: &Rule) -> bool {
        let os_ok = rule.os.as_ref().is_none_or(|os| self.matches_os(os));
        let features_ok = rule.features.as_ref().is_none_or(|wanted| {
            wanted
                .iter()
                .all(|(name, value)| self.features.get(name).copied().unwrap_or(false) == *value)
        });
        os_ok && features_ok
    }

    fn matches_os(&self, rule: &OsRule) -> bool {
        if let Some(name) = &rule.name
            && name != self.os.name()
        {
            return false;
        }
        if let Some(arch) = &rule.arch
            && !self.arch.matches(arch)
        {
            return false;
        }
        if let Some(pattern) = &rule.version {
            // Кривое выражение в чужом JSON — не повод падать: считаем, что не подошло.
            let matched = regex_lite::Regex::new(pattern)
                .map(|regex| regex.is_match(&self.os_version))
                .unwrap_or(false);
            if !matched {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn env(os: Os, arch: Arch, os_version: &str) -> Env {
        Env {
            os,
            arch,
            os_version: os_version.to_string(),
            features: HashMap::new(),
        }
    }

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn no_rules_means_allowed() {
        assert!(env(Os::Linux, Arch::X86_64, "6.1").allows(None));
    }

    #[test]
    fn empty_rule_list_means_disallowed() {
        assert!(!env(Os::Linux, Arch::X86_64, "6.1").allows(Some(&[])));
    }

    #[test]
    fn os_name_rule() {
        let only_windows = rules(r#"[{"action": "allow", "os": {"name": "windows"}}]"#);
        assert!(env(Os::Windows, Arch::X86_64, "10.0").allows(Some(&only_windows)));
        assert!(!env(Os::Linux, Arch::X86_64, "6.1").allows(Some(&only_windows)));
        assert!(!env(Os::Osx, Arch::Arm64, "14.0").allows(Some(&only_windows)));
    }

    #[test]
    fn last_matching_rule_wins() {
        // Классика из старых версий: «всем можно, кроме macOS».
        let not_osx =
            rules(r#"[{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]"#);
        assert!(env(Os::Linux, Arch::X86_64, "6.1").allows(Some(&not_osx)));
        assert!(env(Os::Windows, Arch::X86_64, "10.0").allows(Some(&not_osx)));
        assert!(!env(Os::Osx, Arch::X86_64, "10.15").allows(Some(&not_osx)));
    }

    #[test]
    fn arch_rule() {
        let x86 = rules(r#"[{"action": "allow", "os": {"arch": "x86"}}]"#);
        assert!(env(Os::Windows, Arch::X86, "10.0").allows(Some(&x86)));
        assert!(!env(Os::Windows, Arch::X86_64, "10.0").allows(Some(&x86)));

        let arm = rules(r#"[{"action": "allow", "os": {"name": "osx", "arch": "arm64"}}]"#);
        assert!(env(Os::Osx, Arch::Arm64, "14.0").allows(Some(&arm)));
        assert!(!env(Os::Osx, Arch::X86_64, "14.0").allows(Some(&arm)));
        assert!(!env(Os::Linux, Arch::Arm64, "6.1").allows(Some(&arm)));
    }

    #[test]
    fn os_version_rule_is_a_regex() {
        let windows_10 =
            rules(r#"[{"action": "allow", "os": {"name": "windows", "version": "^10\\."}}]"#);
        assert!(env(Os::Windows, Arch::X86_64, "10.0.19045").allows(Some(&windows_10)));
        assert!(!env(Os::Windows, Arch::X86_64, "6.1.7601").allows(Some(&windows_10)));

        let broken = rules(r#"[{"action": "allow", "os": {"version": "(["}}]"#);
        assert!(!env(Os::Linux, Arch::X86_64, "6.1").allows(Some(&broken)));
    }

    #[test]
    fn feature_rules() {
        let demo = rules(r#"[{"action": "allow", "features": {"is_demo_user": true}}]"#);
        let plain = env(Os::Linux, Arch::X86_64, "6.1");
        assert!(!plain.allows(Some(&demo)));
        assert!(
            plain
                .clone()
                .with_feature("is_demo_user", true)
                .allows(Some(&demo))
        );
        assert!(
            !plain
                .clone()
                .with_feature("is_demo_user", false)
                .allows(Some(&demo))
        );

        // Неизвестную фичу считаем выключенной.
        let unknown = rules(r#"[{"action": "allow", "features": {"something_new": true}}]"#);
        assert!(!plain.allows(Some(&unknown)));
    }
}
