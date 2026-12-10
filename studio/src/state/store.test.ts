import { beforeEach, expect, test } from "vitest";

import { DEFAULT_SEED, DEFAULT_SHOTS, MAX_SHOTS, NEW_FILE_SOURCE, UNTITLED, useStudio } from "./store";

beforeEach(() => {
  localStorage.clear();
  useStudio.setState({ source: "qfhdl 0.1;\n// edited\n", fileName: "mine.qfhdl", filePath: "C:/mine.qfhdl", dirty: false, pendingDiscard: null, shots: DEFAULT_SHOTS, seed: DEFAULT_SEED });
});

test("the Studio samples with the engine's defaults", () => {
  // Same as `qf run` (RunConfig::default), checked on the Rust side too.
  expect(DEFAULT_SHOTS).toBe(1024);
  expect(DEFAULT_SEED).toBe(85961500);
});

test("New opens an untitled template at once when nothing is unsaved", () => {
  useStudio.getState().newFile();
  const s = useStudio.getState();
  expect(s.source).toBe(NEW_FILE_SOURCE);
  expect(s.fileName).toBe(UNTITLED);
  expect(s.filePath).toBeUndefined();
  expect(s.dirty).toBe(false);
  expect(s.pendingDiscard).toBeNull();
});

test("New asks before discarding unsaved changes", () => {
  useStudio.setState({ dirty: true });
  useStudio.getState().newFile();
  expect(useStudio.getState().pendingDiscard).not.toBeNull();
  expect(useStudio.getState().fileName).toBe("mine.qfhdl");

  useStudio.getState().cancelDiscard();
  expect(useStudio.getState().pendingDiscard).toBeNull();
  expect(useStudio.getState().source).toContain("// edited");

  useStudio.getState().newFile();
  useStudio.getState().confirmDiscard();
  expect(useStudio.getState().source).toBe(NEW_FILE_SOURCE);
  expect(useStudio.getState().pendingDiscard).toBeNull();
});

test("loading an example is guarded the same way", () => {
  useStudio.setState({ dirty: true });
  useStudio.getState().loadExample("ghz");
  expect(useStudio.getState().pendingDiscard).not.toBeNull();
  useStudio.getState().confirmDiscard();
  expect(useStudio.getState().fileName).toBe("ghz.qfhdl");
});

test("shots and seed accept only valid values and persist", () => {
  const s = useStudio.getState();
  s.setShots(0);
  s.setShots(MAX_SHOTS + 1);
  s.setShots(2.5);
  s.setSeed(-1);
  s.setSeed(Number.MAX_SAFE_INTEGER + 2);
  expect(useStudio.getState().shots).toBe(DEFAULT_SHOTS);
  expect(useStudio.getState().seed).toBe(DEFAULT_SEED);

  s.setShots(5000);
  s.setSeed(7);
  expect(useStudio.getState().shots).toBe(5000);
  expect(useStudio.getState().seed).toBe(7);
  expect(JSON.parse(localStorage.getItem("qf.studio.run")!)).toEqual({ shots: 5000, seed: 7 });
});
