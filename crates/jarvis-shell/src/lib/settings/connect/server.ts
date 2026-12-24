// What the window says of a server a search found (ADR-0140).

import type { FoundServer } from "../../protocol/FoundServer";
import { texts } from "../../texts";
import type { Service } from "../connections";

/** Whether the server is the service's own: any other may be anyone's. */
export function isOfficial(service: Service): boolean {
  return service.kind === "known" || service.found?.official === true;
}

/** The header of a server a search found, under the service's name as typed. */
export function foundHeader(server: FoundServer, name: string) {
  return {
    service: null,
    name,
    letter: name.charAt(0),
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
  const { url, proposal, found } = service;
  const foundIn = found === null ? null : dialog.origins[found.origin];
  if (found?.official === true) {
    return { url, foundIn, account: proposal.account ? dialog.yourAccount(name) : dialog.noSignIn };
  }
  return { url, foundIn, account: proposal.signIn, scopes: proposal.scopes };
}

/** Who the browser's sign-in page is from. */
export function signInName(service: Service, name: string): string {
  if (service.kind === "known") return service.entry.publisher;
  return service.found === null || service.found.official ? name : service.found.publisher;
}
