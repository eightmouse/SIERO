import { inApp } from "./api";

const onWindows = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");

/**
 * URL for a piece of game art. In the app it comes through the `art://` route,
 * which reads the local art folder; in a plain browser preview it falls back to
 * the local design folder. Game art is never bundled or committed.
 */
export function art(name: string): string {
  if (!inApp) return `/design/art/${name}`;
  return onWindows ? `http://art.localhost/${name}` : `art://localhost/${name}`;
}
