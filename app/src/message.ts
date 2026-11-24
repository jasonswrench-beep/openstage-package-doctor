// The one form every message to the Rust side and the test player takes: a 4-byte little-endian length, that many bytes
// of JSON (the head), then the files' bytes one after another. The Rust side reads it in a11y.rs and player.rs.

export function packFrame(head: unknown, parts: Uint8Array[]): Uint8Array {
  const json = new TextEncoder().encode(JSON.stringify(head));
  const out = new Uint8Array(4 + json.length + parts.reduce((n, p) => n + p.length, 0));
  new DataView(out.buffer).setUint32(0, json.length, true);
  out.set(json, 4);
  let at = 4 + json.length;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/** The head, and the bytes after it. Throws when the message is cut short or its head is not JSON. */
export function unpackFrame(message: Uint8Array): { head: unknown; rest: Uint8Array } {
  if (message.length < 4) throw new Error("The message is empty.");
  const n = new DataView(message.buffer, message.byteOffset, message.byteLength).getUint32(0, true);
  if (4 + n > message.length) throw new Error("The message is cut short.");
  return { head: JSON.parse(new TextDecoder().decode(message.subarray(4, 4 + n))), rest: message.subarray(4 + n) };
}
