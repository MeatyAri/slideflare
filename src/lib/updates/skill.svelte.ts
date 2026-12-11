import { invoke } from '@tauri-apps/api/core';
import { getStoredInstallSource } from './updates.svelte';

/** A coding agent detected on this machine, from the `skill_status` command. */
export interface SkillAgent {
  /** The `skills` CLI's `--agent` id, e.g. `claude-code`. */
  id: string;
  name: string;
  /** Where the agent reads skills, with home shown as `~`. */
  skillsDir: string;
  /**
   * Reads the shared `~/.agents/skills/` itself, where the skill is installed,
   * so it gets the skill with no link and can't be left out on its own.
   */
  shared: boolean;
  /** Picked to get the skill (saved choice, or everything before the first install). */
  chosen: boolean;
  /** Has the skill right now. */
  linked: boolean;
  /** Found since the user last picked agents. */
  new: boolean;
}

/** Shape returned by the `skill_status` command. */
export interface SkillStatus {
  /** The installed copy, `~/.agents/skills/slideflare-slides`. */
  skillDir: string;
  installed: boolean;
  /** A pick has been saved, so updates need no questions. */
  configured: boolean;
  /** `null` when not installed, not checked, or the check failed. */
  updateAvailable: boolean | null;
  checkError: string | null;
  agents: SkillAgent[];
}

/**
 * Reactive controller for the slideflare-slides skill.
 *
 * The first install asks which agents get the skill; after that the pick is
 * remembered by the backend and updates reuse it. Agents found since the last
 * pick are offered on their own. Shared by the update dialog and the tutorial's
 * skill card.
 */
export function createSkillInstaller() {
  const state = $state({
    /** `null` until the first status arrives. */
    status: null as SkillStatus | null,
    /** Whether the last refresh compared against the latest skill. */
    checkRemote: false,
    loading: false,
    /** Showing the full picker for an already configured install. */
    editing: false,
    /** Own-directory agents ticked in the full picker. */
    picked: [] as string[],
    /** New agents ticked in the "found since last time" prompt. */
    pickedNew: [] as string[],
    installing: false,
    message: '',
    error: ''
  });

  const own = (status: SkillStatus) => status.agents.filter((a) => !a.shared);

  /**
   * Re-read the install. With `checkRemote`, also downloads the latest skill
   * and compares it with the installed one.
   */
  async function refresh(checkRemote = state.checkRemote): Promise<void> {
    state.checkRemote = checkRemote;
    state.loading = true;
    try {
      const status = await invoke<SkillStatus>('skill_status', { checkRemote });
      state.status = status;
      state.picked = own(status)
        .filter((a) => a.chosen)
        .map((a) => a.id);
      state.pickedNew = own(status)
        .filter((a) => a.new)
        .map((a) => a.id);
    } catch (e) {
      state.error = String(e);
    } finally {
      state.loading = false;
    }
  }

  function toggleIn(list: string[], id: string): string[] {
    return list.includes(id) ? list.filter((s) => s !== id) : [...list, id];
  }

  /** `agents`: the full set of own-directory agents to link; omit to reuse the saved pick. */
  async function run(agents?: string[]): Promise<void> {
    state.installing = true;
    state.message = '';
    state.error = '';
    try {
      state.message = await invoke<string>('install_skill', {
        userInstallSource: getStoredInstallSource(),
        agents: agents ?? null
      });
      state.editing = false;
    } catch (e) {
      state.error = String(e);
    } finally {
      state.installing = false;
    }
    await refresh();
  }

  return {
    get status() {
      return state.status;
    },
    get loading() {
      return state.loading;
    },
    get editing() {
      return state.editing;
    },
    get picked() {
      return state.picked;
    },
    get pickedNew() {
      return state.pickedNew;
    },
    get installing() {
      return state.installing;
    },
    get message() {
      return state.message;
    },
    get error() {
      return state.error;
    },
    refresh,
    toggle(id: string) {
      state.picked = toggleIn(state.picked, id);
    },
    toggleNew(id: string) {
      state.pickedNew = toggleIn(state.pickedNew, id);
    },
    /** Open the full picker on a configured install, or close it again. */
    setEditing(editing: boolean) {
      state.editing = editing;
      if (!editing && state.status) {
        state.picked = own(state.status)
          .filter((a) => a.chosen)
          .map((a) => a.id);
      }
    },
    /** Install with the agents ticked in the full picker, and save them as the pick. */
    installPicked: () => run(state.picked),
    /** Update for the saved pick. */
    update: () => run(),
    /** Add the ticked new agents to the saved pick and install. */
    addNew() {
      const chosen = state.status ? own(state.status).filter((a) => a.chosen && !a.new) : [];
      return run([...chosen.map((a) => a.id), ...state.pickedNew]);
    },
    /** Leave the new agents out, and stop asking about them. */
    async dismissNew() {
      state.error = '';
      try {
        await invoke('dismiss_new_skill_agents');
      } catch (e) {
        state.error = String(e);
      }
      await refresh();
    }
  };
}

export type SkillInstaller = ReturnType<typeof createSkillInstaller>;
