// Puts a built page into one HTML file.
//
// The page is built with Vite in the `singlefile` mode (see vite.config.ts), which
// inlines every asset into the script and the stylesheet. What is left beside the page
// is that one script and that one stylesheet: this puts them into the page itself, where
// their tags were, and checks that nothing else is left to fetch, and that nothing else
// is left at all.
import { readdirSync, readFileSync } from "node:fs";
import { relative, resolve } from "node:path";

/** The one file the build that is one file should leave. */
const SINGLE_FILE = "index.html";

/**
 * The page in `dir`, with its script and its stylesheet inside it.
 *
 * @param {string} dir where the single-file build was written
 * @returns {string} the whole page
 */
export function singleFileHtml(dir) {
  let html = readFileSync(resolve(dir, SINGLE_FILE), "utf8");
  /** What was put inside the page, which of course is still on disk. */
  const inside = new Set([SINGLE_FILE]);

  const scripts = [...html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"[^>]*><\/script>/g)];
  if (scripts.length !== 1)
    throw Error(
      `the page should have exactly one script to put inside it, and has ${scripts.length}`,
    );
  for (const [tag, src] of scripts) {
    inside.add(fromPage(src));
    const code = readFileSync(resolve(dir, fromPage(src)), "utf8");
    // The parser of an HTML page would take either for the end of the script.
    if (code.includes("<!--"))
      throw Error("the page's script contains `<!--`, which cannot go inside a page as it is");
    html = html.replace(tag, () => `<script type="module">${code.replaceAll("</script", "<\\/script")}</script>`);
  }

  const styles = [...html.matchAll(/<link\b[^>]*rel="stylesheet"[^>]*>/g)];
  if (styles.length > 1)
    throw Error(`the page should have at most one stylesheet to put inside it, and has ${styles.length}`);
  for (const [tag] of styles) {
    const href = /href="([^"]+)"/.exec(tag)?.[1];
    if (!href) throw new Error(`a stylesheet tag without a file to read: ${tag}`);
    inside.add(fromPage(href));
    const css = readFileSync(resolve(dir, fromPage(href)), "utf8");
    if (/<\/style/i.test(css))
      throw Error("the page's stylesheet contains `</style`, which cannot go inside a page as it is");
    html = html.replace(tag, () => `<style>${css}</style>`);
  }

  // Nothing may be left that the page would fetch: neither a file beside it, nor the network.
  const fetches = /<(?:script|link|img|source|audio|iframe)\b[^>]*\b(?:src|href)="(?!data:)[^"]*"/i;
  const leaves = /url\(\s*["']?(?!data:)[^)]*\)|@import\b|import\s*\(\s*["'](?!data:)/;
  if (fetches.test(html) || leaves.test(html))
    throw Error("the page still fetches something from beside it or from the network");

  // Nor may anything else be left beside it. The look above sees what the page's tags and
  // its stylesheet name; a script can also name a file in a plain string. So the build may
  // leave the page and what was put inside it, and nothing else.
  const beside = readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => relative(dir, resolve(entry.parentPath, entry.name)).replaceAll("\\", "/"))
    .filter((path) => !inside.has(path));
  if (beside.length > 0) throw Error(`the build left files beside the page: ${beside.join(", ")}`);
  // One convention for line ends in the file the build writes, whatever the line ends of
  // the files it was made from. The same sources are checked out with CRLF on one system
  // and with LF on another, and a line end of the page's own HTML should not be enough to
  // give the whole file another hash. A carriage return left on its own, where the build
  // replaced the script tag, goes as well.
  return html.replaceAll("\r\n", "\n").replaceAll("\r", "");
}

/** A path as the page refers to it, relative to the page: `./assets/x` is `assets/x`. */
function fromPage(asReferenced) {
  return asReferenced.replace(/^\.\//, "").replace(/^\//, "");
}
