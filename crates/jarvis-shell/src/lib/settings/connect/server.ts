// What the window says of a server a search found (ADR-0140).

import type { FoundServer } from "../../protocol/FoundServer";
import { texts } from "../../texts";
import type { Proposal, Service } from "../connections";

export function serverTag(server: FoundServer): string {
  return server.official ? texts.connections.dialog.official : texts.connections.dialog.unofficial;
}

/** Whether the server is the service's own: any other may be anyone's. */
export function isOfficial(service: Service): boolean {
  return service.kind === "known" || service.found?.official === true;
}

export function serverAccount(proposal: Proposal, name: string): string {
  return proposal.account ? texts.connections.dialog.yourAccount(name) : texts.connections.dialog.noSignIn;
}
