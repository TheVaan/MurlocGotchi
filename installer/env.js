// Where is this page running? The developer console (console.html) is a tool for the person who
// builds the game, not for players: it can set the level of the pet. It is only offered on a local
// instance (tools/installer/serve.sh, a file opened from disk), never on the published site.
// This is a convenience gate, not security: the console only talks to a board that is plugged into
// the player's own computer, and anybody can read this file. Pure function, no DOM: node tests it.

/**
 * True when the page is served from the own computer: the host is `localhost`, `127.0.0.1` or
 * `[::1]`, or the page is a `file:` page. `loc` is a `Location`-like object (default: the page's own).
 */
export function isLocalInstance(loc = globalThis.location) {
  if (!loc) return false;
  if (loc.protocol === "file:") return true;
  const host = String(loc.hostname ?? "").toLowerCase().replace(/^\[|\]$/g, "");
  return host === "localhost" || host === "127.0.0.1" || host === "::1";
}
