<script lang="ts">
  import { onMount } from 'svelte';
  import type { SkillAgent, SkillInstaller } from './skill.svelte';

  interface Props {
    installer: SkillInstaller;
    /** Compare the installed skill with the latest one (the update dialog does). */
    checkUpdates?: boolean;
    /** Center the content, for the tutorial card. */
    centered?: boolean;
  }

  let { installer, checkUpdates = false, centered = false }: Props = $props();

  // Detect on every mount: an agent installed since the last look shows up as
  // soon as the dialog or card is opened again.
  // The local state shows at once; the comparison with the latest skill (a
  // download) fills in after.
  onMount(() => {
    installer.refresh(false).then(() => {
      if (checkUpdates) installer.refresh(true);
    });
  });

  const status = $derived(installer.status);
  /** Agents reading `~/.agents/skills/`: one folder, so one row. */
  const shared = $derived(status?.agents.filter((a) => a.shared) ?? []);
  const own = $derived(status?.agents.filter((a) => !a.shared) ?? []);
  const newAgents = $derived(own.filter((a) => a.new));
  const showPicker = $derived(status !== null && (!status.configured || installer.editing));
  const installedFor = $derived(
    status ? [...shared, ...own.filter((a) => a.chosen && !a.new)].map((a) => a.name) : []
  );
  const names = (agents: SkillAgent[]) => agents.map((a) => a.name).join(', ');

  const buttonClass =
    'rounded-md bg-blue-600 px-4 py-1.5 text-sm font-semibold text-white transition-colors hover:bg-blue-500 disabled:cursor-not-allowed disabled:opacity-40';
  const quietButtonClass =
    'rounded-md px-3 py-1.5 text-sm font-medium text-gray-300 transition-colors hover:bg-white/5 disabled:cursor-not-allowed disabled:opacity-40';
  const rowClass =
    'flex items-center gap-3 rounded px-2 py-1.5 text-left transition-colors hover:bg-white/5';
</script>

{#snippet agentRow(agent: SkillAgent, checked: boolean, onToggle: () => void)}
  <li>
    <label class="{rowClass} cursor-pointer">
      <input
        type="checkbox"
        class="h-4 w-4 shrink-0 accent-blue-500"
        {checked}
        disabled={installer.installing}
        onchange={onToggle}
      />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="text-sm text-gray-100">{agent.name}</span>
        <span class="truncate font-mono text-[11px] text-gray-500">{agent.skillsDir}</span>
      </span>
      {#if agent.linked}
        <span class="shrink-0 text-[11px] text-green-400">installed</span>
      {/if}
    </label>
  </li>
{/snippet}

<div class="flex w-full flex-col gap-2 {centered ? 'max-w-md items-center text-center' : ''}">
  {#if status === null}
    <p class="text-xs text-gray-400">
      {checkUpdates ? 'Checking the skill…' : 'Looking for coding agents…'}
    </p>
  {:else if status.agents.length === 0 && !status.installed}
    <p class="text-xs leading-relaxed text-yellow-400">
      No supported coding agents found on this machine. Install one (Claude Code, Codex, Cursor, …)
      and check again.
    </p>
  {:else if showPicker}
    <p class="text-xs text-gray-400">Install for:</p>
    <ul
      class="flex max-h-56 w-full flex-col gap-1 overflow-y-auto rounded-md border border-white/10 bg-gray-900/60 p-1"
    >
      {#if shared.length > 0}
        <!-- These all read the folder the skill is installed into: always on. -->
        <li>
          <div class={rowClass} title="These agents all read the folder the skill lives in">
            <input
              type="checkbox"
              class="h-4 w-4 shrink-0 accent-blue-500"
              checked
              disabled
              aria-label="Shared folder agents, always included"
            />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="text-sm text-gray-100">{names(shared)}</span>
              <span class="truncate font-mono text-[11px] text-gray-500">
                {shared[0].skillsDir} · shared folder, always included
              </span>
            </span>
            {#if status.installed}
              <span class="shrink-0 text-[11px] text-green-400">installed</span>
            {/if}
          </div>
        </li>
      {/if}
      {#each own as agent (agent.id)}
        {@render agentRow(agent, installer.picked.includes(agent.id), () =>
          installer.toggle(agent.id)
        )}
      {/each}
    </ul>
    <p class="text-[11px] leading-relaxed text-gray-500">
      Installed once into <code class="font-mono">{status.skillDir}</code> and linked into the others.
    </p>
    <div class="flex items-center gap-2 {centered ? 'mt-1' : ''}">
      <button
        class={buttonClass}
        disabled={installer.installing || (shared.length === 0 && installer.picked.length === 0)}
        onclick={() => installer.installPicked()}
      >
        {installer.installing ? 'Installing…' : status.installed ? 'Save' : 'Install skill'}
      </button>
      {#if installer.editing}
        <button
          class={quietButtonClass}
          disabled={installer.installing}
          onclick={() => installer.setEditing(false)}
        >
          Cancel
        </button>
      {/if}
    </div>
  {:else}
    <!-- Configured: no questions, unless new agents turned up. -->
    <p class="text-xs leading-relaxed text-gray-300">
      {#if installedFor.length > 0}
        Installed for {installedFor.join(', ')}.
      {:else}
        Installed in <code class="font-mono">{status.skillDir}</code>.
      {/if}
      <button
        class="text-xs text-blue-400 underline transition-colors hover:text-blue-300 disabled:opacity-40"
        disabled={installer.installing}
        onclick={() => installer.setEditing(true)}
      >
        Change agents
      </button>
    </p>

    {#if !status.installed}
      <button
        class="{buttonClass} {centered ? '' : 'self-start'}"
        disabled={installer.installing}
        onclick={() => installer.update()}
      >
        {installer.installing ? 'Installing…' : 'Install skill'}
      </button>
    {:else if checkUpdates}
      {#if installer.loading && !installer.installing}
        <p class="text-xs text-gray-400">Checking for skill updates…</p>
      {:else if status.checkError}
        <p class="text-xs break-all text-yellow-400">
          Couldn't check for skill updates: {status.checkError}
        </p>
      {:else if status.updateAvailable}
        <p class="text-sm text-blue-300">Update available</p>
        <button
          class="{buttonClass} {centered ? '' : 'self-start'}"
          disabled={installer.installing}
          onclick={() => installer.update()}
        >
          {installer.installing ? 'Updating…' : 'Update skill'}
        </button>
      {:else if status.updateAvailable === false}
        <p class="text-sm text-gray-400">The skill is up to date.</p>
      {/if}
    {/if}

    {#if newAgents.length > 0}
      <div
        class="flex w-full flex-col gap-2 rounded-md border border-blue-500/30 bg-blue-500/5 p-3"
      >
        <p class="text-xs leading-relaxed text-gray-300">
          Found since you last installed the skill. Add it for {newAgents.length === 1
            ? 'this agent'
            : 'these agents'} too?
        </p>
        <ul class="flex flex-col gap-1">
          {#each newAgents as agent (agent.id)}
            {@render agentRow(agent, installer.pickedNew.includes(agent.id), () =>
              installer.toggleNew(agent.id)
            )}
          {/each}
        </ul>
        <div class="flex items-center gap-2 {centered ? 'justify-center' : ''}">
          <button
            class={buttonClass}
            disabled={installer.installing || installer.pickedNew.length === 0}
            onclick={() => installer.addNew()}
          >
            {installer.installing ? 'Installing…' : 'Add'}
          </button>
          <button
            class={quietButtonClass}
            disabled={installer.installing}
            onclick={() => installer.dismissNew()}
          >
            No thanks
          </button>
        </div>
      </div>
    {/if}
  {/if}

  {#if installer.message}
    <p class="text-xs break-all text-green-400">{installer.message}</p>
  {/if}
  {#if installer.error}
    <p class="text-xs break-all text-red-400">{installer.error}</p>
  {/if}
</div>
