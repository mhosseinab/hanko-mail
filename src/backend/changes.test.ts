import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { changeQueue } from "./changes";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const slow = (ms: number) => () => new Promise<void>((r) => setTimeout(r, ms));

test("a change that takes long is told, and its end; a quick one is not", async () => {
  const queue = changeQueue();
  const heard: boolean[] = [];
  queue.onSaving((saving) => heard.push(saving));
  void queue.change(slow(50));
  await vi.advanceTimersByTimeAsync(2000);
  expect(heard).toEqual([]);
  void queue.change(slow(3000));
  await vi.advanceTimersByTimeAsync(1000);
  expect(heard).toEqual([true]);
  await vi.advanceTimersByTimeAsync(3000);
  expect(heard).toEqual([true, false]);
});

test("changes that wait behind a slow one are told of once, until the last is stored", async () => {
  const queue = changeQueue();
  const heard: boolean[] = [];
  const off = queue.onSaving((saving) => heard.push(saving));
  void queue.change(slow(2000));
  void queue.change(slow(2000));
  await vi.advanceTimersByTimeAsync(3000);
  expect(heard).toEqual([true]);
  await vi.advanceTimersByTimeAsync(2000);
  expect(heard).toEqual([true, false]);
  off();
  void queue.change(slow(2000));
  await vi.advanceTimersByTimeAsync(5000);
  expect(heard).toEqual([true, false]);
});

test("a change that fails after long is told to have ended", async () => {
  const queue = changeQueue();
  const heard: boolean[] = [];
  queue.onSaving((saving) => heard.push(saving));
  const failed = queue.change(() => new Promise((_, no) => setTimeout(() => no("full"), 1000)));
  void failed.catch(() => undefined);
  await vi.advanceTimersByTimeAsync(1500);
  await expect(failed).rejects.toBe("full");
  expect(heard).toEqual([true, false]);
});
