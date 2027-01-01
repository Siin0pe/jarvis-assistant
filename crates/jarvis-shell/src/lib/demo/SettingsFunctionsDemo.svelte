<script lang="ts">
  // `?demo=settings_functions`: « Fonctions » with the validated mockup's
  // functions, in its order, and its one connection, for the comparison
  // bench. Dev only.
  import list from "../protocol/fixtures/outcomes/plugin.list.json";
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import SettingsDemo from "./SettingsDemo.svelte";

  const listed = (list as Extract<CommandOutcome, { status: "plugins" }>).plugins;

  function plugin(id: string): PluginInfo {
    const found = listed.find((one) => one.manifest.plugin.id === id);
    if (found === undefined) throw new Error(`no plugin ${id} in the fixture`);
    return found;
  }

  /** « Fichiers et écran » with three tools, as the mockup draws it open. */
  const files = structuredClone(plugin("jarvis.files"));
  files.manifest.engine!.tools.splice(3);
  const study = structuredClone(plugin("jarvis.reminders"));
  study.manifest.plugin.id = "jarvis.study";
  study.manifest.plugin.name = { en: "Révisions" };

  const plugins: PluginInfo[] = [
    plugin("jarvis.weather"),
    plugin("jarvis.websearch"),
    files,
    plugin("jarvis.office"),
    plugin("jarvis.reminders"),
    plugin("jarvis.mail_templates"),
    plugin("jarvis.notes"),
    study,
  ];

  function answer(command: Command): CommandOutcome | null {
    if (command.type === "plugin.list") return { status: "plugins", plugins };
    if (command.type !== "connection.list") return null;
    return {
      status: "connections",
      connections: [
        {
          connection: { kind: "online", id: "gmail", name: "Gmail", url: "https://mail.example/mcp", publisher: null },
          state: { status: "connected", tools: [] },
        },
      ],
    };
  }
</script>

<SettingsDemo section="functions" stream="theme_switch" {answer} />
