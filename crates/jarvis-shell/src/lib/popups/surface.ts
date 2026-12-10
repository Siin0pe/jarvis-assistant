// The protocol's popup surfaces (JAR-169, ADR-0067) in the shapes the HUD's
// components already draw (JAR-161 to JAR-163): typed text and numbers only,
// never HTML. Two shapes differ on purpose, and are mapped here: an answer's
// parts are untagged, and a file change carries its status, with the instant
// an undo finished.

import type { FileChangePopup } from "../protocol/FileChangePopup";
import type { MailTemplatePopup } from "../protocol/MailTemplatePopup";
import type { OfficeChangesPopup } from "../protocol/OfficeChangesPopup";
import type { SourcesPopup } from "../protocol/SourcesPopup";
import type { FileChange, FileChangeStatus } from "./file/change";
import type { MailTemplate } from "./mail/template";
import type { OfficeChanges, SlideRendered } from "./office/changes";
import type { WebAnswer } from "./web/sources";

/** The web search's answer, its citations and its sources. */
export function webAnswerOf(popup: SourcesPopup): WebAnswer {
  return {
    question: popup.question,
    query: popup.query,
    answer: popup.answer.map((paragraph) =>
      paragraph.map((part) => (part.kind === "text" ? { text: part.text } : { cite: part.cite })),
    ),
    sources: popup.sources,
  };
}

/** The change to a file, its lines and where it stands. */
export function fileChangeOf(popup: FileChangePopup): FileChange {
  return {
    file: popup.file,
    folder: popup.folder,
    changedAtMs: popup.changedAtMs,
    lines: popup.lines,
  };
}

/**
 * Where a file change stands. The protocol's `undone` carries no instant of
 * its own: the popup shows the file as it is again from the moment it is
 * shown.
 */
export function fileStatusOf(popup: FileChangePopup, shownAtMs: number): FileChangeStatus {
  switch (popup.status) {
    case "applied":
      return { kind: "applied" };
    case "undoing":
      return { kind: "undoing" };
    case "undone":
      return { kind: "undone", atMs: shownAtMs };
  }
}

/** The e-mail template shown, as one entry of the component's list. */
export function mailTemplateOf(popup: MailTemplatePopup): MailTemplate {
  return {
    id: popup.name,
    name: popup.name,
    to: popup.to,
    subject: popup.subject,
    body: popup.body,
    fields: popup.fields,
  };
}

/** The changes made in an Office document. */
export function officeChangesOf(popup: OfficeChangesPopup): OfficeChanges {
  return {
    app: popup.app,
    document: popup.document,
    changes: popup.changes,
  };
}

/** The slide's render and its check, when the popup carries one. */
export function slideOf(popup: OfficeChangesPopup): SlideRendered | null {
  const slide = popup.slide;
  if (slide === null) return null;
  return { document: popup.document, ...slide };
}
