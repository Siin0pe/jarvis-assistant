// The Sources panel's pages (JAR-144): the pages read for the answer shown.
//
// The core does not say yet which pages a tool read: a `ToolResult` carries
// text and images only. JAR-170 adds them (MCP's `resource_link` content,
// a title and an address per page, from `jarvis.websearch`, JAR-24); until
// then the panel is fed only by the demo (`&sources`), and the application
// shows no Sources panel.

/** One page read for the answer. */
export interface Source {
  /** Its title. */
  title: string;
  /** The site it comes from, as the mockup shows it: `jestjs.io`. */
  site: string;
}
