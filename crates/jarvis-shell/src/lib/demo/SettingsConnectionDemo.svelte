<script lang="ts">
  // `?demo=settings_connection[_rights|_address|_waiting|_ready|_program|_program_missing][_light]&t=2000`:
  // the window that adds a connection, opened over « Fonctions » and played
  // up to one screen. Its answers are written here: no fixture scripts the
  // `connection.*` commands. The `theme_switch` stream is light from 1 s to
  // 4 s. The part stays `aria-busy` until the screen is drawn, so a capture
  // waits for it. Dev only.
  import { tick } from "svelte";
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionSearch } from "../protocol/ConnectionSearch";
  import type { ConnectionState } from "../protocol/ConnectionState";
  import type { FoundServer } from "../protocol/FoundServer";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";
  import SettingsDemo from "./SettingsDemo.svelte";

  const demo = new URLSearchParams(location.search).get("demo") ?? "";
  const light = demo.endsWith("_light");
  const screen = demo.replace(/^settings_connection_?/, "").replace(/_?light$/, "");

  const ADDRESS = "https://mcp.atelier.example/mcp";
  const FOUND = "https://mcp.notion.com/mcp";
  const found = (url: string, publisher: string, official: boolean): FoundServer => ({
    url,
    publisher,
    origin: "registry",
    official,
  });
  // What each search screen types, and what the search answers.
  const SEARCHES: Partial<Record<string, { typed: string; search: ConnectionSearch }>> = {
    found: { typed: "Notion", search: { result: "found", servers: [found(FOUND, "notion.com", true)] } },
    unofficial: {
      typed: "Carnet Plus",
      search: { result: "found", servers: [found("https://carnet-mcp.example/mcp", "carnet-mcp.example", false)] },
    },
    servers: {
      typed: "Carnet Plus",
      search: {
        result: "found",
        servers: [
          found("https://carnet-mcp.example/mcp", "carnet-mcp.example", false),
          found("https://mcp.carnet.example/mcp", "carnet.example", false),
          found("https://notes.atelier.example/mcp", "atelier.example", false),
        ],
      },
    },
    none: { typed: "Zorglub", search: { result: "not_found" } },
    unreachable: { typed: "Notion", search: { result: "registry_unreachable" } },
  };
  const GMAIL = "https://gmailmcp.googleapis.com/mcp/v1";

  const ANSWERS: Partial<Record<Command["type"], CommandOutcome>> = {
    "connection.list": { status: "connections", connections: [] },
    "connection.catalogue": {
      status: "connection_catalogue",
      entries: [
        {
          id: "google_calendar",
          name: { en: "Google Calendar", fr: "Google Agenda" },
          connectionName: "Google Agenda",
          publisher: "Google",
          url: "https://calendarmcp.googleapis.com/mcp/v1",
          reads: ["events", "calendars", "free_time"],
          changes: ["create_events", "update_events", "answer_invitations"],
          signIn: "client_of_jarvis",
          summary: {
            en: "Your events and availability",
            fr: "Tes événements et tes disponibilités",
          },
          example: { en: "What do I have tomorrow?", fr: "Qu'est-ce que j'ai demain ?" },
          icon: "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5M8 14h3M13 14h3M8 17h3",
          link: {
            title: { en: "Link your Google Calendar", fr: "Lier ton agenda Google" },
            gives: {
              en: "I will be able to read your events.",
              fr: "Je pourrai lire tes événements.",
            },
            action: { en: "Link my calendar", fr: "Lier mon agenda" },
          },
        },
        {
          id: "gmail",
          name: { en: "Gmail", fr: "Gmail" },
          connectionName: "Gmail",
          publisher: "Google",
          url: GMAIL,
          reads: ["mail", "drafts", "labels", "filters"],
          changes: ["write_drafts", "send_mail", "label_mail", "create_filters", "mark_spam", "trash_mail"],
          signIn: "client_of_jarvis",
          summary: {
            en: "Your e-mails and drafts. Requires a Gmail mailbox.",
            fr: "Tes mails et tes brouillons. Il faut une boîte Gmail.",
          },
          example: {
            en: "Did I get any important e-mails today?",
            fr: "J'ai reçu des e-mails importants aujourd'hui ?",
          },
          icon: "M3 6h18v13H3zM3 7l9 7 9-7",
          link: {
            title: { en: "Link your Gmail mailbox", fr: "Lier ta boîte Gmail" },
            gives: {
              en: "I will be able to read your e-mails.",
              fr: "Je pourrai lire tes mails.",
            },
            action: { en: "Link my mailbox", fr: "Lier ma boîte" },
          },
        },
      ],
    },
    "connection.inspect": {
      status: "connection_metadata",
      metadata: {
        url: ADDRESS,
        authorization: { issuer: "https://login.atelier.example", scopes: ["notes.read"], registration: "dynamic" },
      },
    },
    "connection.add": {
      status: "connection",
      connection: {
        connection: { kind: "online", id: "demo-gmail", name: "Gmail", url: GMAIL, publisher: "Google" },
        state: { status: "disconnected" },
      },
    },
    "connection.add_local": {
      status: "connection",
      connection: {
        connection: { kind: "local", id: "demo-notes", name: "Mes notes", command: "npx", args: [], env: [] },
        state: { status: "disconnected" },
      },
    },
    "connection.connect": { status: "accepted" },
    "connection.disconnect": { status: "accepted" },
  };

  function answer(command: Command, store: HudStore): CommandOutcome | Promise<CommandOutcome> | null {
    if (command.type === "connection.search") {
      const search = SEARCHES[screen]?.search;
      // The search screen itself: no answer comes.
      return search === undefined ? new Promise(() => {}) : { status: "connection_search", search };
    }
    // The server read is the one asked for.
    if (command.type === "connection.inspect" && command.url !== ADDRESS) {
      return {
        status: "connection_metadata",
        metadata: {
          url: command.url,
          authorization: { issuer: new URL(command.url).origin, scopes: [], registration: "dynamic" },
        },
      };
    }
    if (command.type === "connection.connect") {
      const seq = (store.state.seq ?? 0) + 1;
      const state: ConnectionState =
        screen === "ready"
          ? { status: "connected", tools: [] }
          : screen === "program_missing"
            ? { status: "failed", failure: "command_not_found" }
            : { status: "authorizing" };
      const event = { type: "connection.state" as const, connectionId: command.connectionId, state };
      setTimeout(() => store.receive({ seq, tsMs: seq, turnId: null, event }), 0);
    }
    return ANSWERS[command.type] ?? null;
  }

  let busy = $state(true);
  let root: HTMLElement | undefined = $state();

  /** The element `find` gives, once the page has drawn it. */
  async function drawn<T extends Element>(find: () => T | null | undefined): Promise<T> {
    for (;;) {
      const found = find();
      if (found) return found;
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
  }

  const button = (label: string) =>
    drawn(() => [...(root?.querySelectorAll("button") ?? [])].find((one) => one.textContent?.trim() === label));

  async function play(): Promise<void> {
    (await button(texts.connections.add)).click();
    const field = await drawn(() => root?.querySelector<HTMLInputElement>('input[role="combobox"]'));
    const gmail = await drawn(() => root?.querySelector<HTMLElement>('[role="option"][id$="-gmail"]'));
    const enter = async (value: string) => {
      field.value = value;
      field.dispatchEvent(new Event("input", { bubbles: true }));
      await tick();
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    };
    const dialog = texts.connections.dialog;
    const searched = SEARCHES[screen]?.typed;
    if (screen === "program" || screen === "program_missing") {
      (await button(texts.connections.local.open)).click();
      (await button(texts.connections.local.addVariable)).click();
      await drawn(() => root?.querySelector("fieldset input"));
      const fields = [...(root?.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("dialog input, dialog textarea") ?? [])];
      ["Mes notes", "npx", "-y\n@example/notes", "NOTES_KEY", "demo"].forEach((value, index) => {
        fields[index].value = value;
        fields[index].dispatchEvent(new Event("input", { bubbles: true }));
      });
      await tick();
      if (screen === "program_missing") {
        (await button(texts.connections.local.add)).click();
        await button(texts.connections.local.change);
      }
    } else if (screen === "address") {
      await enter(ADDRESS);
      await button(texts.connections.connect);
    } else if (screen === "searching") {
      await enter("Notion");
      await button(dialog.stop);
    } else if (searched !== undefined) {
      await enter(searched);
      if (screen === "found") await button(dialog.proceed);
      else if (screen === "unofficial") await button(dialog.proceedAnyway);
      else if (screen === "servers") await drawn(() => root?.querySelector('[role="option"]:nth-child(3)'));
      else if (screen === "none") await button(dialog.searchAgain);
      else await button(texts.connections.retry);
    } else if (screen === "rights" || screen === "waiting" || screen === "ready") {
      gmail.click();
      const connect = await button(texts.connections.connect);
      if (screen === "waiting") {
        connect.click();
        await button(texts.connections.dialog.reopen);
      } else if (screen === "ready") {
        connect.click();
        await button(texts.connections.dialog.try);
      }
    }
    await tick();
    busy = false;
  }

  void play();
</script>

<div bind:this={root} aria-busy={busy} class="contents">
  <SettingsDemo section="functions" stream={light ? "theme_switch" : "profile_switch"} {answer} />
</div>

<style>
  /* Lays out nothing: the window fills the page as in every other demo. */
  .contents {
    display: contents;
  }
</style>
