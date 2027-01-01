// What the window says of a server a search found (ADR-0238).

import type { CatalogueEntry } from "../../protocol/CatalogueEntry";
import type { FoundServer } from "../../protocol/FoundServer";
import { language } from "../../language.svelte";
import { localized } from "../../localized";
import { texts } from "../../texts";
import { proposedName, type Service } from "../connections";

/** Whether the server is the service's own: any other may be anyone's. */
export function isOfficial(service: Service): boolean {
  return service.kind === "known" || (service.kind === "found" && service.server.official);
}

/** The header of a server of the catalogue. */
export function knownHeader(entry: CatalogueEntry) {
  return {
    icon: entry.icon,
    name: localized(entry.name, language()),
    tag: texts.connections.dialog.knownBy(entry.publisher),
    trusted: true,
  };
}

/** The letter drawn for a server a search found. */
export function letterOf(name: string): string {
  return name.charAt(0);
}

/** The header of a server a search found, under the service's name as typed. */
export function foundHeader(server: FoundServer, name: string) {
  return {
    icon: null,
    name,
    letter: letterOf(name),
    tag: server.official ? texts.connections.dialog.official : texts.connections.dialog.unofficial,
    trusted: server.official,
    warned: !server.official,
  };
}

/**
 * What is known of a server before it is added. Only the service's own server
 * is called the user's account with the service: another one says who signs
 * them in, and which rights it asks.
 */
export function factsOf(service: Service, name: string) {
  const dialog = texts.connections.dialog;
  if (service.kind === "known") {
    return { url: service.entry.url, account: dialog.yourAccount(service.entry.publisher) };
  }
  const { url, proposal } = service;
  const foundIn = service.kind === "found" ? dialog.origins[service.server.origin] : null;
  if (service.kind === "found" && service.server.official) {
    return { url, foundIn, account: proposal.account ? dialog.yourAccount(name) : dialog.noSignIn };
  }
  return { url, foundIn, account: proposal.signIn, scopes: proposal.scopes };
}

/** Who the browser's sign-in page is from. */
export function signInName(service: Service, name: string): string {
  if (service.kind === "known") return service.entry.publisher;
  if (service.kind === "found" && !service.server.official) {
    return service.server.publisher.trim() || proposedName(service.url);
  }
  return name;
}
