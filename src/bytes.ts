/**
 * Bytes and error messages, shared by the page and the engine worker.
 */

/**
 * The bytes a URL holds. A data URL, which a build that is one file uses to carry its
 * assets, is decoded where it stands: a page opened from the file system may not be
 * allowed to fetch even a data URL. Anything else is fetched.
 */
export async function bytesAt(url: string): Promise<Uint8Array<ArrayBuffer>> {
  if (url.startsWith("data:")) {
    return decodeDataUrl(url);
  }
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`could not load ${url}: the page answered ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}

/** Decodes a base64 data URL. */
function decodeDataUrl(url: string): Uint8Array<ArrayBuffer> {
  const comma = url.indexOf(",");
  if (!url.slice(0, comma).endsWith(";base64")) {
    throw new Error("could not read a data URL: it is not base64");
  }
  const binary = atob(url.slice(comma + 1));
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

/** What went wrong, as a sentence. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
