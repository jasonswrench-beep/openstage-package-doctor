import { test } from "node:test";
import assert from "node:assert/strict";
import { packFrame, unpackFrame } from "./message.ts";

test("a message comes back as it went in, also from the middle of a larger buffer", () => {
  const bytes = new Uint8Array([1, 2, 3, 250]);
  const message = packFrame({ token: "ab", name: "Kurs \u00e9.zip", part: 2 }, [bytes.subarray(0, 2), bytes.subarray(2)]);
  const inside = new Uint8Array(message.length + 10);
  inside.set(message, 7);
  for (const m of [message, inside.subarray(7, 7 + message.length)]) {
    const { head, rest } = unpackFrame(m);
    assert.deepEqual(head, { token: "ab", name: "Kurs \u00e9.zip", part: 2 });
    assert.deepEqual([...rest], [1, 2, 3, 250]);
  }
});

test("a message cut short is refused in words", () => {
  const message = packFrame({ name: "x" }, []);
  assert.throws(() => unpackFrame(message.subarray(0, 3)), /empty/);
  assert.throws(() => unpackFrame(message.subarray(0, message.length - 1)), /cut short/);
});
