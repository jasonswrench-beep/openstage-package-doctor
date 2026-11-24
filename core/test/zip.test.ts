import { test } from "node:test";
import assert from "node:assert/strict";
import { MAX_ENTRY, oversized, ZipArchive, ZipError } from "../src/zip.ts";
import { openPackage } from "../src/open.ts";
import { ids, makeZip, PAGE, scorm12 } from "./helpers.ts";

test("lists entries and reads stored and deflated files", () => {
  const zip = new ZipArchive(makeZip([
    { name: "a.txt", data: "stored text" },
    { name: "folder/b.txt", data: "deflated text ".repeat(50), method: 8 },
    { name: "folder/" },
  ]));
  assert.equal(zip.entries.length, 3);
  const [a, b, dir] = zip.entries;
  assert.equal(new TextDecoder().decode(zip.read(a!)), "stored text");
  assert.equal(new TextDecoder().decode(zip.read(b!)), "deflated text ".repeat(50));
  assert.ok(b!.packedSize < b!.size);
  assert.equal(dir!.isDirectory, true);
});

test("a wrong checksum is reported as damage", () => {
  const zip = new ZipArchive(makeZip([{ name: "a.txt", data: "x", wrongCrc: true }]));
  assert.throws(() => zip.read(zip.entries[0]!), ZipError);
});

/** The most memory for arrays that running `f` set aside at once, to show that nothing large was. */
function largestArray(f: () => void): number {
  const Real = globalThis.Uint8Array;
  let most = 0;
  globalThis.Uint8Array = new Proxy(Real, {
    construct(target, args, self) {
      if (typeof args[0] === "number") most = Math.max(most, args[0]);
      return Reflect.construct(target, args, self);
    },
  });
  try {
    f();
  } finally {
    globalThis.Uint8Array = Real;
  }
  return most;
}

test("a file that claims a size it cannot have is refused before any memory is set aside for it", () => {
  for (const [claimedSize, why] of [[0xfffffff0, /more than it can hold/], [300 * 1024 * 1024, /more than it can hold/]] as const) {
    const zip = new ZipArchive(makeZip([{ name: "big.html", data: "tiny ".repeat(40), method: 8, claimedSize }]));
    let error: ZipError | undefined;
    const most = largestArray(() => {
      try {
        zip.read(zip.entries[0]!);
      } catch (e) {
        error = e as ZipError;
      }
    });
    assert.equal(error?.code, "too-large");
    assert.match(error!.message, why);
    assert.ok(most < 1024 * 1024, `${most} bytes were set aside`);
  }
});

test("which sizes are believed: ordinary files and long videos are, a bomb and a file over the limit are not", () => {
  const MB = 1024 * 1024;
  const at = (size: number, packedSize: number, method = 8) => oversized({ path: "f", size, packedSize, method });
  assert.equal(at(0, 2), undefined);
  assert.equal(at(50 * MB, MB), undefined, "well-packed text");
  assert.equal(at(1500 * MB, 1490 * MB), undefined, "a long video, deflated");
  assert.equal(at(1500 * MB, 1500 * MB, 0), undefined, "a long video, stored");
  assert.match(at(1100 * MB, 1.1 * MB)!, /far more than an ordinary file/);
  assert.match(at(MAX_ENTRY + 1, MAX_ENTRY + 1, 0)!, /more than the 2\.0 GB Package Doctor unpacks/);
  assert.match(at(3 * MB, 100)!, /more than it can hold/);
  // As tight as deflate goes, for real: a file of nothing but zeros is still opened.
  const zip = new ZipArchive(makeZip([{ name: "zeros.bin", data: new Uint8Array(8 * MB), method: 8 }]));
  assert.ok(zip.entries[0]!.size > zip.entries[0]!.packedSize * 900);
  assert.equal(zip.read(zip.entries[0]!).length, 8 * MB);
});

test("such a file is a problem in the report, said once and in words, and the rest of the package is still read", () => {
  const r = openPackage(makeZip([...good, { name: "page2.html", data: "x".repeat(50), method: 8, claimedSize: 0xfffffff0 }]), "x.zip");
  const found = r.findings.filter((f) => f.file === "page2.html");
  assert.deepEqual(found.map((f) => f.id), ["zip-oversized"]);
  assert.equal(found[0]!.severity, "problem");
  assert.match(found[0]!.detail, /page2\.html is \d+ bytes in the zip and says it unpacks to 4\.0 GB/);
  assert.equal(r.kind, "scorm12");
  const bad = openPackage(makeZip([{ name: "imsmanifest.xml", data: scorm12(), method: 8, claimedSize: 0xfffffff0 }, good[1]!]), "x.zip");
  assert.deepEqual(bad.findings.filter((f) => f.file === "imsmanifest.xml").map((f) => f.id), ["zip-oversized"]);
});

test("a file that is not a zip, and a zip cut short", () => {
  assert.throws(() => new ZipArchive(new TextEncoder().encode("just some text, not a zip at all")), (e: ZipError) => e.code === "not-a-zip");
  const whole = makeZip([{ name: "a.txt", data: "hello" }]);
  assert.throws(() => new ZipArchive(whole.subarray(0, whole.length - 30)), (e: ZipError) => e.code === "damaged");
});

test("names: backslashes become slashes in the path, the raw name is kept, and the UTF-8 marker is read", () => {
  const latin = new Uint8Array([0x63, 0x61, 0x66, 0x82, 0x2e, 0x68, 0x74, 0x6d]); // "café.htm" in code page 437
  const zip = new ZipArchive(makeZip([
    { name: "images\\logo.png", data: "x" },
    { name: "résumé.html", data: "x", utf8Flag: true },
    { name: "", nameBytes: latin, data: "x" },
  ]));
  assert.equal(zip.entries[0]!.path, "images/logo.png");
  assert.equal(zip.entries[0]!.rawName, "images\\logo.png");
  assert.equal(zip.entries[1]!.path, "résumé.html");
  assert.equal(zip.entries[1]!.utf8Name, true);
  assert.equal(zip.entries[2]!.path, "café.htm");
  assert.equal(zip.entries[2]!.nonAsciiName, true);
  assert.equal(zip.entries[2]!.utf8Name, false);
});

const good = [
  { name: "imsmanifest.xml", data: scorm12(), method: 8 },
  { name: "index.html", data: PAGE, method: 8 },
];

test("zip problems an LMS would refuse", () => {
  assert.deepEqual(ids(openPackage(new TextEncoder().encode("not a zip"), "x.zip")), ["zip-unreadable"]);
  assert.deepEqual(ids(openPackage(makeZip([]), "x.zip")), ["zip-empty"]);
  assert.ok(ids(openPackage(makeZip([...good, { name: "secret.html", data: "x", encrypted: true }]), "x.zip")).includes("zip-encrypted"));
  assert.ok(ids(openPackage(makeZip([...good, { name: "big.bin", data: "x", method: 12 }]), "x.zip")).includes("zip-method"));
  assert.ok(ids(openPackage(makeZip([...good, { name: "images\\a.png", data: "x" }]), "x.zip")).includes("zip-backslash"));
  assert.ok(ids(openPackage(makeZip([...good, { name: "../evil.html", data: "x" }]), "x.zip")).includes("zip-unsafe-path"));
  assert.ok(ids(openPackage(makeZip([...good, { name: "index.html", data: PAGE }]), "x.zip")).includes("zip-duplicate"));
  assert.ok(ids(openPackage(makeZip([good[0]!, { name: "index.html", data: PAGE, wrongCrc: true }]), "x.zip")).includes("zip-damaged"));
  assert.ok(ids(openPackage(makeZip([{ name: "imsmanifest.xml", data: scorm12(), wrongCrc: true }, good[1]!]), "x.zip")).includes("zip-damaged"));
});

test("harmless leftovers and nested zips are notes", () => {
  const r = openPackage(makeZip([...good, { name: "__MACOSX/._index.html", data: "x" }, { name: ".DS_Store", data: "x" }, { name: "extra/other.zip", data: "x" }]), "x.zip");
  assert.equal(r.findings.find((f) => f.id === "zip-junk")?.severity, "note");
  assert.equal(r.findings.find((f) => f.id === "zip-nested")?.severity, "note");
  assert.deepEqual(ids(r, "problem"), []);
});

test("names stored without the UTF-8 marker are a warning; marked ones are not", () => {
  const cp437 = new Uint8Array([0x63, 0x61, 0x66, 0x82, 0x2e, 0x70, 0x6e, 0x67]);
  assert.ok(ids(openPackage(makeZip([...good, { name: "", nameBytes: cp437, data: "x" }]), "x.zip"), "warning").includes("zip-name-encoding"));
  assert.ok(!ids(openPackage(makeZip([...good, { name: "café.png", data: "x", utf8Flag: true }]), "x.zip")).includes("zip-name-encoding"));
});

test("sizes and totals", () => {
  const r = openPackage(makeZip(good), "x.zip");
  assert.equal(r.totals.files, 2);
  assert.equal(r.totals.size, scorm12().length + PAGE.length);
  assert.ok(r.findings.some((f) => f.id === "zip-size" && f.severity === "note"));
});
