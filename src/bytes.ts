/**
 * Bytes and error messages, shared by the page and the engine worker.
 */

/**
 * The bytes of the Arena component, which the page offers for download and hashes. They
 * are fetched from where the build put them: beside the page in a site that is served,
 * and from inside the page's script, as a data URL, in a build that is one file.
 *
 * @param {string} url where the build put the component
 * @returns {Promise<Uint8Array<ArrayBuffer>>} the component, byte for byte as built
 */
export async function componentBytes(url: string): Promise<Uint8Array<ArrayBuffer>> {
  let response: Response;
  try {
    response = await fetch(url);
  } catch (error) {
    throw new Error(`the browser would not fetch it (${messageOf(error)})`);
  }
  if (!response.ok) {
    // A data URL is the whole component in text, far too long for a sentence.
    const from = url.startsWith("data:") ? "from inside this page" : `from ${url}`;
    throw new Error(`it is not where the build put it, ${from}: the page answered ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}

/** What went wrong, as a sentence. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
