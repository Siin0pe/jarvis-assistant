// What the window that adds a connection shows.

import type { CatalogueId } from "../../protocol/CatalogueId";
import type { ConnectionId } from "../../protocol/ConnectionId";
import type { ConnectionInfo } from "../../protocol/ConnectionInfo";
import type { FoundServer } from "../../protocol/FoundServer";
import type { Sentence } from "../../texts";
import type { Service } from "../connections";

export type View =
  | { kind: "choose" }
  | { kind: "reading" }
  | { kind: "searching"; typed: string }
  | { kind: "servers"; typed: string; servers: readonly FoundServer[] }
  | { kind: "found"; service: Service }
  | { kind: "unread"; title: Sentence; advice: Sentence | null; again: { run: () => void; label: Sentence } | null }
  | { kind: "added"; service: CatalogueId | null; name: string; connectionId: ConnectionId }
  | { kind: "rights"; service: Service }
  | { kind: "unsupported"; name: string }
  /** The form of a program installed on the computer. */
  | { kind: "local" }
  /** `service` is `null` for a local program. */
  | { kind: "follow"; service: Service | null; info: ConnectionInfo };
