// The functions whose window the `function_window` demos open, each played
// on data kept in memory: what its tools answer, in the plugin's own words,
// and which of them read (run unseen, as the core runs a tool whose effect reads).
// Dev only.

import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { PluginId } from "../protocol/PluginId";
import type { PluginInfo } from "../protocol/PluginInfo";

/** A function with a window, as a demo plays it. */
export interface WindowPlugin {
  id: PluginId;
  /** Its tools that read: answered at once, with no turn. */
  reads: ReadonlySet<string>;
  /** What the plugin answers `tool` with `args`, its data changed as it would. */
  answer(tool: string, args: Record<string, unknown>): string;
  /** Its entry in `plugin.list`, made from another function's when the core's list lacks it. */
  info(listed: PluginInfo[]): PluginInfo | null;
}

/** `outcome`'s plugins with `added`'s entry, unless it lists that function already. */
export function listedWith(outcome: CommandOutcome, added: WindowPlugin): CommandOutcome {
  if (outcome.status !== "plugins") return outcome;
  if (outcome.plugins.some((known) => known.manifest.plugin.id === added.id)) return outcome;
  const entry = added.info(outcome.plugins);
  return entry === null ? outcome : { ...outcome, plugins: [...outcome.plugins, entry] };
}

/** The reminders: three to come. */
export function reminders(): WindowPlugin {
  const list = new Map([
    ["r1", ["Appeler Paul", "once", "2026-12-14 09:00"]],
    ["r2", ["Sortir les poubelles", "every Monday, Thursday", "2026-12-15 19:30"]],
    ["r3", ["Payer le loyer", "every month", "2027-01-05 08:00"]],
  ]);
  function listed(): string {
    if (list.size === 0) return "No reminder.";
    return [...list].map(([id, [text, repeat, next]]) => `- ${id}: « ${text} » (${repeat}), rings ${next} (UTC+01:00)`).join("\n");
  }
  return {
    id: "jarvis.reminders" as PluginId,
    reads: new Set(["reminders.list"]),
    answer(tool, args) {
      const id = String(args.id ?? "");
      if (tool === "reminders.done") list.delete(id);
      if (tool === "reminders.update" && list.has(id)) list.get(id)![2] = String(args.at).replace("T", " ");
      if (tool === "reminders.create") list.set(`r${list.size + 10}`, [String(args.text), "once", String(args.at).replace("T", " ")]);
      return tool === "reminders.list" ? listed() : "Done.";
    },
    info: () => null,
  };
}

/** The revision cards: three decks, three cards due today. */
export function study(): WindowPlugin {
  const decks = [
    { name: "Histoire", cards: 12 },
    { name: "Chimie", cards: 5 },
    { name: "Anglais", cards: 8 },
  ];
  const due = [
    { id: 3, deck: "Histoire", front: "Année de la prise de la Bastille ?", back: "1789" },
    { id: 7, deck: "Histoire", front: "Qui a signé l'édit de Nantes ?", back: "Henri IV, en 1598" },
    { id: 12, deck: "Chimie", front: "Quel est le symbole du sodium ?", back: "Na" },
  ];
  let next = 40;
  function decksText(): string {
    const lines = decks.map(({ name, cards }) => {
      const today = due.filter((card) => card.deck === name).length;
      return `- « ${name} »: ${cards} ${cards === 1 ? "card" : "cards"}, ${today} due today`;
    });
    return ["Decks:", ...lines].join("\n");
  }
  function dueText(): string {
    if (due.length === 0) return "No card due today.";
    const cards = due.map((card) => `- card ${card.id} in « ${card.deck} »\n  Q: ${card.front}\n  A: ${card.back}`);
    return [`Cards due today: ${due.length}`, ...cards].join("\n");
  }
  return {
    id: "jarvis.study" as PluginId,
    reads: new Set(["study.decks", "study.cards_due"]),
    answer(tool, args) {
      if (tool === "study.decks") return decksText();
      if (tool === "study.cards_due") return dueText();
      if (tool === "study.review_card") {
        const index = due.findIndex((card) => card.id === args.id);
        if (index >= 0) due.splice(index, 1);
      }
      if (tool === "study.add_card") {
        const name = String(args.deck);
        const known = decks.find((deck) => deck.name.toLowerCase() === name.toLowerCase());
        if (known === undefined) decks.push({ name, cards: 1 });
        else known.cards += 1;
        due.push({ id: next++, deck: known?.name ?? name, front: String(args.front), back: String(args.back) });
      }
      return "Done.";
    },
    info(listed) {
      const model = listed.find((plugin) => plugin.manifest.front?.window != null);
      if (model === undefined) return null;
      const tool = (name: string, fr: string, readOnly: boolean) => ({
        ...model.manifest.engine!.tools[0],
        name,
        effect: readOnly
          ? { changes: false, reversible: true, leaves: false, ask: "never" as const }
          : { changes: true, reversible: true, leaves: false, ask: "never" as const },
        shallow: false,
        label: { en: name, fr },
      });
      return {
        ...model,
        manifest: {
          ...model.manifest,
          plugin: {
            ...model.manifest.plugin,
            id: "jarvis.study" as PluginId,
            name: { en: "Study", fr: "Révisions" },
            description: {
              en: "Reads your courses, writes a revision sheet and corrected exercises, quizzes you orally and keeps your question-and-answer cards to review.",
              fr: "Lit tes cours, écrit une fiche de révision et des exercices corrigés, t'interroge à l'oral et garde tes fiches question-réponse à revoir.",
            },
            defaultEnabled: false,
            permissions: ["files"],
            icon: "icon.svg",
          },
          engine: {
            ...model.manifest.engine!,
            mcp: [{ name: "study", bin: "jarvis-study" }],
            tools: [
              tool("study.decks", "Lister les paquets de révision", true),
              tool("study.cards_due", "Lister les fiches du jour", true),
              tool("study.add_card", "Ajouter une fiche", false),
              tool("study.review_card", "Noter une fiche révisée", false),
            ],
          },
        },
        state: { status: "running" },
        iconSvg:
          '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="1.5">' +
          '<path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2zM22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z"/></svg>',
      };
    },
  };
}

/** The mail templates: three, with their fields. */
export function mailTemplates(): WindowPlugin {
  const templates = new Map([
    ["Relance devis", ["Devis {numéro}", "Bonjour {prénom},\n\nle devis {numéro} attend ta réponse.\nBonne journée"]],
    ["Merci", ["", "Merci pour ton aide, {prénom}."]],
    ["Rendez-vous", ["Rendez-vous du {jour}", "Bonjour,\nje te propose de nous voir {jour} à {heure}."]],
  ]);
  /** The template's fields, each once, subject first, as the plugin reads them. */
  function fields(subject: string, body: string): string[] {
    return [...new Set([...`${subject}${body}`.matchAll(/\{([^{}]+)\}/g)].map((m) => m[1].trim()))];
  }
  function listed(): string {
    if (templates.size === 0) return "The user has no mail template.";
    const lines = ["Mail templates:"];
    for (const [name, [subject, body]] of templates) {
      const named = fields(subject, body);
      lines.push(`- « ${name} » · ${named.length === 0 ? "no field" : `fields: ${named.join(", ")}`}`);
      lines.push(`  Subject: ${subject}`, `  Text: ${body.replaceAll("\n", "\n  ")}`);
    }
    return lines.join("\n");
  }
  return {
    id: "jarvis.mail_templates" as PluginId,
    reads: new Set(["mail_templates.list"]),
    answer(tool, args) {
      const name = String(args.name ?? "");
      if (tool === "mail_templates.add") templates.set(name, [String(args.subject ?? ""), String(args.body)]);
      if (tool === "mail_templates.remove") templates.delete(name);
      if (tool === "mail_templates.update") {
        const kept = [...templates].map(([key, value]): [string, string[]] =>
          key === name ? [String(args.newName ?? name), [String(args.subject ?? ""), String(args.body)]] : [key, value],
        );
        templates.clear();
        for (const [key, value] of kept) templates.set(key, value);
      }
      return tool === "mail_templates.list" ? listed() : "Done.";
    },
    info: () => null,
  };
}

/** The notes: three, the newest first. */
export function notes(): WindowPlugin {
  const list = new Map<string, [string, string]>([
    ["n1", ["Pointure de Sam : 38", "2026-12-01"]],
    ["n2", ["Idée cadeau pour Alex : le livre sur les jardins japonais, ou un abonnement d'un an à la revue", "2026-12-20"]],
    ["n3", ["Le code du local est 4821", "2026-12-24"]],
  ]);
  let next = 4;
  function line(id: string, text: string, date: string): string {
    const one = text.replace(/\s+/g, " ");
    return `- ${id}: « ${one.length > 80 ? `${one.slice(0, 80).trimEnd()}…` : one} » (${date})`;
  }
  function listed(query: string): string {
    if (list.size === 0) return "The user has no note.";
    const wanted = query.trim().toLowerCase();
    const found = [...list].reverse().filter(([, [text]]) => text.toLowerCase().includes(wanted));
    if (found.length === 0) return "No note holds the text of the query.";
    return [`${found.length} notes, the newest first:`, ...found.map(([id, [text, date]]) => line(id, text, date))].join("\n");
  }
  return {
    id: "jarvis.notes" as PluginId,
    reads: new Set(["notes.list", "notes.read"]),
    answer(tool, args) {
      const id = String(args.id ?? "");
      if (tool === "notes.list") return listed(String(args.query ?? ""));
      if (tool === "notes.read") {
        const [text, date] = list.get(id) ?? ["", ""];
        return `Note ${id}, noted on ${date}:\n  ${text.replaceAll("\n", "\n  ")}`;
      }
      if (tool === "notes.add") list.set(`n${next++}`, [String(args.text), "2026-12-24"]);
      if (tool === "notes.update" && list.has(id)) list.get(id)![0] = String(args.text);
      if (tool === "notes.remove") list.delete(id);
      return "Done.";
    },
    info: () => null,
  };
}

/** The files: a journal of four changes, newest first. */
export function files(): WindowPlugin {
  const changes = [
    { at: 1_797_256_800, action: "rename", path: "/home/léa/Images/photo1.jpg", to: "/home/léa/Images/plage.jpg" },
    { at: 1_797_253_200, action: "move", path: "/home/léa/Téléchargements/facture.pdf", to: "/home/léa/Documents/facture.pdf" },
    { at: 1_797_249_600, action: "write", path: "/home/léa/Documents/courses.txt" },
    { at: 1_797_170_400, action: "delete", path: "/home/léa/Bureau/brouillon.txt" },
  ];
  return {
    id: "jarvis.files" as PluginId,
    reads: new Set(["files.recent"]),
    answer: (tool) => (tool === "files.recent" ? JSON.stringify({ changes }) : "Done."),
    info: () => null,
  };
}
