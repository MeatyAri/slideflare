//! The `slideflare-slides` agent skill: which agents get it, installing it, and
//! telling whether the installed copy is current.
//!
//! Layout on disk: one real copy in `~/.agents/skills/slideflare-slides`, which
//! the agents reading `~/.agents/skills/` (Codex, Cursor, Pi, ...) see directly,
//! and a symlink to it in the skills directory of every other agent the user
//! picked (Claude Code, Windsurf, ...).
//!
//! The pick is remembered in the app's config dir, so updates reinstall for the
//! same agents without asking. The only time the user is asked again is when an
//! agent with its own directory turns up that wasn't there at the last pick.

pub mod agents;
mod archive;

use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::updater::effective_source;
use agents::{Agent, Roots};

pub use agents::SKILL_NAME;

const SKILL_REPO: &str = "MeatyAri/slideflare-slides";
/// Pinned to `latest` so a stale cached copy can't install to paths that no
/// longer match [`agents`].
const SKILLS_CLI: &str = "skills@latest";

/// The user's pick, as saved after an install.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// Agents with their own skills dir that get a link.
    pub agents: Vec<String>,
    /// Every own-dir agent the user has been asked about, picked or not. An
    /// agent outside this list is new and gets asked about.
    pub seen: Vec<String>,
}

/// Where everything lives. Separate from the process environment so tests can
/// point it at a scratch directory.
#[derive(Debug, Clone)]
pub struct Env {
    pub roots: Roots,
    pub choice_file: PathBuf,
}

impl Env {
    pub fn from_env() -> Result<Self, String> {
        let config = dirs::config_dir()
            .ok_or_else(|| "could not locate the config directory".to_string())?;
        Ok(Self {
            roots: Roots::from_env()?,
            choice_file: config.join("slideflare").join("skill.json"),
        })
    }

    fn load_choice(&self) -> Option<Choice> {
        let raw = std::fs::read_to_string(&self.choice_file).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn save_choice(&self, choice: &Choice) -> Result<(), String> {
        if let Some(dir) = self.choice_file.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        }
        let json = serde_json::to_string_pretty(choice).map_err(|e| e.to_string())?;
        std::fs::write(&self.choice_file, json)
            .map_err(|e| format!("could not save agent choice: {e}"))
    }
}

/// A detected agent, as the frontend sees it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    /// Where the agent reads skills, with the home directory as `~`.
    pub skills_dir: String,
    /// Reads `~/.agents/skills/` itself, so it always has the skill once it is
    /// installed and there is nothing to pick.
    pub shared: bool,
    /// Picked to get the skill: from the saved choice, or every agent when
    /// nothing was saved yet.
    pub chosen: bool,
    /// Has the skill: a link to the installed copy, or for a shared agent the
    /// installed copy itself.
    pub linked: bool,
    /// Turned up since the user last picked.
    pub new: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillStatus {
    /// The installed copy, with the home directory as `~`.
    pub skill_dir: String,
    pub installed: bool,
    /// A pick has been saved, so updates need no questions.
    pub configured: bool,
    /// `None` when not installed, not checked, or the check failed.
    pub update_available: Option<bool>,
    pub check_error: Option<String>,
    pub agents: Vec<AgentInfo>,
}

/// Everything about the install that can be read from disk.
fn local_status(env: &Env) -> SkillStatus {
    let r = &env.roots;
    let home = r.skill_home();
    let installed = home.join("SKILL.md").is_file();
    let choice = env.load_choice();

    let agents = agents::detected(r)
        .iter()
        .map(|a| {
            let shared = a.is_shared(r);
            AgentInfo {
                id: a.id.to_string(),
                name: a.name.to_string(),
                skills_dir: r.tilde(&a.skills_dir),
                shared,
                chosen: shared
                    || choice
                        .as_ref()
                        .is_none_or(|c| c.agents.iter().any(|id| id == a.id)),
                linked: if shared {
                    installed
                } else {
                    archive::is_link_to(&a.skill_dir(), &home)
                },
                new: !shared
                    && choice
                        .as_ref()
                        .is_some_and(|c| !c.seen.iter().any(|id| id == a.id)),
            }
        })
        .collect();

    SkillStatus {
        skill_dir: r.tilde(&home),
        installed,
        configured: choice.is_some(),
        update_available: None,
        check_error: None,
        agents,
    }
}

/// Where the skill stands. With `check_remote`, also downloads the current
/// skill and compares it file by file with the installed copy — an update is
/// available only when they differ, or a picked agent lost its link.
pub async fn status(env: &Env, check_remote: bool) -> SkillStatus {
    let mut status = local_status(env);
    if !check_remote || !status.installed {
        return status;
    }
    match archive::download()
        .await
        .and_then(|bytes| archive::archive_files(&bytes))
    {
        Ok(files) => {
            let current = archive::matches(&files, &env.roots.skill_home());
            let links_ok = status
                .agents
                .iter()
                .all(|a| a.shared || !a.chosen || a.linked);
            status.update_available = Some(!(current && links_ok));
        }
        Err(e) => status.check_error = Some(e),
    }
    status
}

#[tauri::command]
pub async fn skill_status(check_remote: bool) -> Result<SkillStatus, String> {
    Ok(status(&Env::from_env()?, check_remote).await)
}

/// Install or update the skill.
///
/// `agents` is the full set of agents to link, by `skills` CLI id; agents that
/// read `~/.agents/skills/` need no link and are accepted but ignored. `None`
/// reuses the saved choice, or on a first install every detected agent. The
/// set is saved as the new choice, and links of agents no longer in it are
/// removed.
///
/// Runs `skills add` through `bunx`/`npx` when either is on `PATH`; without a
/// runner, or when it fails, downloads the repo tarball and does the same
/// placement here.
pub async fn install(
    env: &Env,
    user_install_source: Option<&str>,
    agents: Option<Vec<String>>,
) -> Result<String, String> {
    let r = &env.roots;
    let saved = env.load_choice();
    let detected = agents::detected(r);
    let own =
        |list: Vec<Agent>| -> Vec<Agent> { list.into_iter().filter(|a| !a.is_shared(r)).collect() };

    // Only an explicit pick, or the first install, is a decision about the
    // detected agents. A plain update reuses the saved pick and must leave
    // agents found since then to be asked about.
    let decided = agents.is_some() || saved.is_none();
    let targets: Vec<Agent> = match (agents, &saved) {
        (Some(ids), _) => own(agents::by_ids(r, &ids)?),
        // A saved agent that has since been uninstalled is kept in the choice
        // but not linked: that would recreate its directory.
        (None, Some(choice)) => own(agents::by_ids(r, &choice.agents)?)
            .into_iter()
            .filter(Agent::is_present)
            .collect(),
        (None, None) => own(detected.clone()),
    };

    let (source, _) = effective_source(user_install_source);
    let runner_error = match source
        .skill_runners()
        .into_iter()
        .find(|runner| which::which(runner).is_ok())
    {
        Some(runner) => run_skills_cli(runner, &targets, r).err(),
        None => Some(String::new()),
    };
    if let Some(runner_error) = runner_error {
        install_from_archive(&targets, r).await.map_err(|e| {
            if runner_error.is_empty() {
                e
            } else {
                format!("{runner_error}; fallback download also failed: {e}")
            }
        })?;
    }

    // Drop links the user no longer wants. Only links to our copy are touched.
    let home = r.skill_home();
    for agent in own(agents::known(r)) {
        if !targets.iter().any(|t| t.id == agent.id) {
            archive::unlink(&agent.skill_dir(), &home);
        }
    }

    if decided {
        let mut choice = saved.unwrap_or_default();
        choice.agents = targets.iter().map(|a| a.id.to_string()).collect();
        for id in own(detected.clone())
            .iter()
            .map(|a| a.id)
            .chain(targets.iter().map(|a| a.id))
        {
            if !choice.seen.iter().any(|s| s == id) {
                choice.seen.push(id.to_string());
            }
        }
        env.save_choice(&choice)?;
    }

    let names: Vec<&str> = detected
        .iter()
        .filter(|a| a.is_shared(r))
        .chain(targets.iter())
        .map(|a| a.name)
        .collect();
    Ok(if names.is_empty() {
        format!("Skill installed to {}.", r.tilde(&home))
    } else {
        format!("Skill installed for {}.", names.join(", "))
    })
}

#[tauri::command]
pub async fn install_skill(
    user_install_source: Option<String>,
    agents: Option<Vec<String>>,
) -> Result<String, String> {
    install(&Env::from_env()?, user_install_source.as_deref(), agents).await
}

/// Record that the user saw the new agents and chose not to add them.
pub fn dismiss_new(env: &Env) -> Result<(), String> {
    let r = &env.roots;
    let mut choice = env.load_choice().unwrap_or_default();
    for agent in agents::detected(r) {
        if !agent.is_shared(r) && !choice.seen.iter().any(|s| s == agent.id) {
            choice.seen.push(agent.id.to_string());
        }
    }
    env.save_choice(&choice)
}

#[tauri::command]
pub fn dismiss_new_skill_agents() -> Result<(), String> {
    dismiss_new(&Env::from_env()?)
}

fn run_skills_cli(runner: &str, targets: &[Agent], r: &Roots) -> Result<(), String> {
    // `universal` is the shared `~/.agents/skills/`. Naming it alongside the
    // others makes the CLI keep the real copy there and symlink the rest; with
    // a single target it would otherwise copy. `-g` installs per user rather
    // than into whatever directory the app was started from, `-y` because
    // there is no terminal to answer prompts.
    let out = Command::new(runner)
        .args([SKILLS_CLI, "add", SKILL_REPO, "-g", "-y", "-a", "universal"])
        .args(targets.iter().map(|a| a.id))
        .current_dir(&r.home)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run {runner}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(format!("{runner} {SKILLS_CLI} failed: {detail}"));
    }
    // The CLI decides placement itself; make sure every target really ended up
    // as a link before calling it done.
    let home = r.skill_home();
    for agent in targets {
        archive::link(&agent.skill_dir(), &home)?;
    }
    Ok(())
}

async fn install_from_archive(targets: &[Agent], r: &Roots) -> Result<(), String> {
    let bytes = archive::download().await?;
    let home = r.skill_home();
    archive::install_home(&bytes, &home)?;
    for agent in targets {
        archive::link(&agent.skill_dir(), &home)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::archive::tests::scratch;
    use super::*;

    fn env(name: &str) -> (Env, PathBuf) {
        let root = scratch(name);
        let env = Env {
            roots: Roots::for_home(&root),
            choice_file: root.join("config/skill.json"),
        };
        (env, root)
    }

    fn agent<'a>(status: &'a SkillStatus, id: &str) -> &'a AgentInfo {
        status.agents.iter().find(|a| a.id == id).unwrap()
    }

    #[test]
    fn first_run_picks_every_agent_and_flags_none_new() {
        let (env, root) = env("first");
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::create_dir_all(root.join(".codex")).unwrap();

        let status = local_status(&env);
        assert!(!status.configured && !status.installed);
        let claude = agent(&status, "claude-code");
        assert!(claude.chosen && !claude.shared && !claude.new);
        assert!(agent(&status, "codex").shared);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn saved_choice_drives_chosen_and_new() {
        let (env, root) = env("saved");
        for dir in [".claude", ".codex", ".roo", ".codeium/windsurf"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        env.save_choice(&Choice {
            agents: vec!["claude-code".into()],
            seen: vec!["claude-code".into(), "roo".into()],
        })
        .unwrap();

        let status = local_status(&env);
        assert!(status.configured);
        let claude = agent(&status, "claude-code");
        assert!(claude.chosen && !claude.new);
        // Seen and declined: not picked, not asked about again.
        let roo = agent(&status, "roo");
        assert!(!roo.chosen && !roo.new);
        // Arrived after the pick.
        let windsurf = agent(&status, "windsurf");
        assert!(!windsurf.chosen && windsurf.new);
        // Shared agents are never "new": they get the skill regardless.
        assert!(!agent(&status, "codex").new);

        dismiss_new(&env).unwrap();
        assert!(!agent(&local_status(&env), "windsurf").new);
        assert_eq!(env.load_choice().unwrap().agents, ["claude-code"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn linked_reflects_symlink_to_installed_copy() {
        let (env, root) = env("linked");
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        let home = env.roots.skill_home();
        archive::install_home(&archive::tests::tarball(&[("SKILL.md", "x")]), &home).unwrap();
        let claude_skill = root.join(".claude/skills").join(SKILL_NAME);

        assert!(!agent(&local_status(&env), "claude-code").linked);
        archive::link(&claude_skill, &home).unwrap();
        let status = local_status(&env);
        assert!(status.installed);
        assert!(agent(&status, "claude-code").linked);
        let _ = std::fs::remove_dir_all(&root);
    }
}
