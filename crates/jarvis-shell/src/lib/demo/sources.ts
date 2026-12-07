// The pages the Sources panel shows in demo, `&sources` (JAR-144): the
// mockup's three. Dev only. The core cannot say yet which pages a tool read
// (JAR-170); once it can, a Rust fixture carries them and this list goes.

import type { Source } from "../fullscreen/panels/sources";

/** The mockup's pages (`01-plein-ecran.png`). */
export const demoSources: Source[] = [
  { title: "Statut de la CI du projet", site: "github.com" },
  { title: "Délais de connexion dans Jest", site: "jestjs.io" },
  { title: "Pool de connexions PostgreSQL", site: "postgresql.org" },
];
