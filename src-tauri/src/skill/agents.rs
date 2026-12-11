//! Coding agents the `slideflare-slides` skill can be installed for.
//!
//! Agents disagree on where they read skills from: Codex, Cursor, Pi and a
//! dozen others share `~/.agents/skills/`, while Claude Code, Windsurf, Goose
//! and the rest each keep their own directory. Installing into one place only
//! reaches some of them.
//!
//! The skill itself lives once, in the shared directory; every agent with a
//! directory of its own gets a symlink to it (see [`super`]). This table exists
//! so the app can detect agents *before* installing (to offer only the ones
//! present), tell which of them read the shared directory and which need a
//! link, and still install without Node or Bun. The ids are the `skills` CLI's
//! `--agent` values and the paths mirror its agent table (`skills@1.10`), so
//! both install routes put the skill in the same place. Keep them in step when
//! that table changes.

use std::path::{Path, PathBuf};

/// Name of the skill's directory inside an agent's skills directory.
pub const SKILL_NAME: &str = "slideflare-slides";

/// One agent this app knows how to install the skill for.
#[derive(Debug, Clone)]
pub struct Agent {
    /// The `skills` CLI's `--agent` id.
    pub id: &'static str,
    pub name: &'static str,
    /// The agent counts as present when any of these exists.
    markers: Vec<PathBuf>,
    /// Global directory the agent reads skills from.
    pub skills_dir: PathBuf,
}

impl Agent {
    pub fn is_present(&self) -> bool {
        self.markers.iter().any(|m| m.exists())
    }

    pub fn skill_dir(&self) -> PathBuf {
        self.skills_dir.join(SKILL_NAME)
    }

    /// True when this agent reads the shared directory, so it gets the skill
    /// without a link of its own.
    pub fn is_shared(&self, r: &Roots) -> bool {
        self.skills_dir == r.shared_dir()
    }
}

/// Directories the agent table is resolved against. Separate from the process
/// environment so tests can point it at a scratch home.
#[derive(Debug, Clone)]
pub struct Roots {
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME`, else `~/.config` — on every platform, as the `skills`
    /// CLI resolves it.
    pub config: PathBuf,
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub vibe: PathBuf,
    pub hermes: PathBuf,
    pub grok: PathBuf,
}

impl Roots {
    /// `~/.agents/skills`: read by many agents directly, and where the one real
    /// copy of the skill lives.
    pub fn shared_dir(&self) -> PathBuf {
        self.home.join(".agents").join("skills")
    }

    /// The installed skill itself.
    pub fn skill_home(&self) -> PathBuf {
        self.shared_dir().join(SKILL_NAME)
    }

    /// Show a path with the home directory as `~`.
    pub fn tilde(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rel) => Path::new("~").join(rel).display().to_string(),
            Err(_) => path.display().to_string(),
        }
    }

    /// Plain defaults under `home`, ignoring the environment.
    pub fn for_home(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            config: home.join(".config"),
            claude: home.join(".claude"),
            codex: home.join(".codex"),
            vibe: home.join(".vibe"),
            hermes: home.join(".hermes"),
            grok: home.join(".grok"),
        }
    }

    /// Defaults with the agents' own environment overrides applied.
    pub fn from_env() -> Result<Self, String> {
        let home = dirs::home_dir().ok_or_else(|| "could not locate home directory".to_string())?;
        let mut roots = Self::for_home(&home);
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(dir) = var("XDG_CONFIG_HOME") {
            roots.config = dir;
        }
        for (name, slot) in [
            ("CLAUDE_CONFIG_DIR", &mut roots.claude),
            ("CODEX_HOME", &mut roots.codex),
            ("VIBE_HOME", &mut roots.vibe),
            ("HERMES_HOME", &mut roots.hermes),
            ("GROK_HOME", &mut roots.grok),
        ] {
            if let Some(dir) = var(name) {
                *slot = dir;
            }
        }
        Ok(roots)
    }
}

/// Every agent the app knows about, present or not.
pub fn known(r: &Roots) -> Vec<Agent> {
    let home = |p: &str| r.home.join(p);
    let config = |p: &str| r.config.join(p);
    // Agents that read the shared `~/.agents/skills/` globally.
    let shared = r.shared_dir();

    let agent = |id, name, markers: Vec<PathBuf>, skills_dir: PathBuf| Agent {
        id,
        name,
        markers,
        skills_dir,
    };

    vec![
        agent(
            "claude-code",
            "Claude Code",
            vec![r.claude.clone()],
            r.claude.join("skills"),
        ),
        agent("codex", "Codex", vec![r.codex.clone()], shared.clone()),
        agent("cursor", "Cursor", vec![home(".cursor")], shared.clone()),
        agent(
            "gemini-cli",
            "Gemini CLI",
            vec![home(".gemini")],
            shared.clone(),
        ),
        agent(
            "github-copilot",
            "GitHub Copilot",
            vec![home(".copilot")],
            shared.clone(),
        ),
        agent(
            "opencode",
            "OpenCode",
            vec![config("opencode")],
            shared.clone(),
        ),
        agent("amp", "Amp", vec![config("amp")], shared.clone()),
        agent("cline", "Cline", vec![home(".cline")], shared.clone()),
        agent("pi", "Pi", vec![home(".pi/agent")], shared.clone()),
        agent("warp", "Warp", vec![home(".warp")], shared.clone()),
        agent("zed", "Zed", vec![config("zed")], shared.clone()),
        agent(
            "kilo",
            "Kilo Code",
            vec![home(".kilo"), home(".kilocode")],
            shared.clone(),
        ),
        agent("droid", "Droid", vec![home(".factory")], shared.clone()),
        agent(
            "kimi-code-cli",
            "Kimi Code CLI",
            vec![home(".kimi-code"), home(".kimi")],
            shared,
        ),
        agent(
            "antigravity",
            "Antigravity",
            vec![home(".gemini/antigravity")],
            home(".gemini/config/skills"),
        ),
        agent(
            "windsurf",
            "Windsurf",
            vec![home(".codeium/windsurf")],
            home(".codeium/windsurf/skills"),
        ),
        agent(
            "goose",
            "Goose",
            vec![config("goose")],
            config("goose/skills"),
        ),
        agent("roo", "Roo Code", vec![home(".roo")], home(".roo/skills")),
        agent(
            "continue",
            "Continue",
            vec![home(".continue")],
            home(".continue/skills"),
        ),
        agent(
            "kiro-cli",
            "Kiro CLI",
            vec![home(".kiro")],
            home(".kiro/skills"),
        ),
        agent(
            "qwen-code",
            "Qwen Code",
            vec![home(".qwen")],
            home(".qwen/skills"),
        ),
        // Crush uses `~/.config` literally, not `$XDG_CONFIG_HOME`.
        agent(
            "crush",
            "Crush",
            vec![home(".config/crush")],
            home(".config/crush/skills"),
        ),
        agent(
            "augment",
            "Augment",
            vec![home(".augment")],
            home(".augment/skills"),
        ),
        agent(
            "junie",
            "Junie",
            vec![home(".junie")],
            home(".junie/skills"),
        ),
        agent("trae", "Trae", vec![home(".trae")], home(".trae/skills")),
        agent(
            "openhands",
            "OpenHands",
            vec![home(".openhands")],
            home(".openhands/skills"),
        ),
        agent(
            "qoder",
            "Qoder",
            vec![home(".qoder")],
            home(".qoder/skills"),
        ),
        agent(
            "codebuddy",
            "CodeBuddy",
            vec![home(".codebuddy")],
            home(".codebuddy/skills"),
        ),
        agent(
            "tabnine-cli",
            "Tabnine CLI",
            vec![home(".tabnine")],
            home(".tabnine/agent/skills"),
        ),
        agent(
            "rovodev",
            "Rovo Dev",
            vec![home(".rovodev")],
            home(".rovodev/skills"),
        ),
        agent(
            "devin",
            "Devin for Terminal",
            vec![config("devin")],
            config("devin/skills"),
        ),
        agent(
            "mistral-vibe",
            "Mistral Vibe",
            vec![r.vibe.clone()],
            r.vibe.join("skills"),
        ),
        agent(
            "hermes-agent",
            "Hermes Agent",
            vec![r.hermes.clone()],
            r.hermes.join("skills"),
        ),
        agent(
            "grok",
            "Grok Build",
            vec![r.grok.clone()],
            r.grok.join("skills"),
        ),
    ]
}

/// The known agents that are present on this machine.
pub fn detected(r: &Roots) -> Vec<Agent> {
    known(r).into_iter().filter(Agent::is_present).collect()
}

/// Look up agents by id, failing on the first one this app doesn't know.
pub fn by_ids(r: &Roots, ids: &[String]) -> Result<Vec<Agent>, String> {
    let all = known(r);
    let mut picked: Vec<Agent> = Vec::new();
    for id in ids {
        let agent = all.iter().find(|a| a.id == id).ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|a| a.id).collect();
            format!("unknown agent '{id}' (known: {})", names.join(", "))
        })?;
        if !picked.iter().any(|a| a.id == agent.id) {
            picked.push(agent.clone());
        }
    }
    Ok(picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sf_agents_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ids_are_unique() {
        let all = known(&Roots::for_home(Path::new("/h")));
        let mut ids: Vec<&str> = all.iter().map(|a| a.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    #[test]
    fn claude_code_has_its_own_dir_and_codex_shares() {
        let roots = Roots::for_home(Path::new("/h"));
        let all = known(&roots);
        let get = |id| all.iter().find(|a| a.id == id).unwrap();
        assert_eq!(
            get("claude-code").skills_dir,
            Path::new("/h/.claude/skills")
        );
        assert_eq!(get("codex").skills_dir, Path::new("/h/.agents/skills"));
        assert_eq!(get("cursor").skills_dir, Path::new("/h/.agents/skills"));
    }

    #[test]
    fn detects_only_agents_whose_marker_exists() {
        let home = scratch("detect");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(home.join(".pi/agent")).unwrap();
        // A skills dir with no agent behind it detects nothing.
        std::fs::create_dir_all(home.join(".agents/skills")).unwrap();

        let ids: Vec<&str> = detected(&Roots::for_home(&home))
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(ids, ["claude-code", "pi"]);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn shows_home_as_tilde() {
        let roots = Roots::for_home(Path::new("/h"));
        assert_eq!(
            Path::new(&roots.tilde(Path::new("/h/.claude/skills"))),
            Path::new("~").join(".claude/skills")
        );
        assert_eq!(roots.tilde(Path::new("/elsewhere")), "/elsewhere");
    }

    #[test]
    fn shared_agents_are_the_ones_reading_agents_dir() {
        let roots = Roots::for_home(Path::new("/h"));
        let all = known(&roots);
        let get = |id| all.iter().find(|a| a.id == id).unwrap();
        assert!(get("codex").is_shared(&roots));
        assert!(!get("claude-code").is_shared(&roots));
    }

    #[test]
    fn rejects_unknown_ids_and_dedups() {
        let roots = Roots::for_home(Path::new("/h"));
        let err = by_ids(&roots, &["nope".into()]).unwrap_err();
        assert!(err.contains("unknown agent 'nope'"));
        assert!(err.contains("claude-code"));
        let picked = by_ids(&roots, &["codex".into(), "codex".into()]).unwrap();
        assert_eq!(picked.len(), 1);
    }
}
