#!/usr/bin/env node
// Set a task's status in docs/plans/redesign-tasks.json.
// Usage: node scripts/task-status.mjs R0-1 done ["blocked reason"]
import { readFileSync, writeFileSync } from "node:fs";
const file = new URL("../docs/plans/redesign-tasks.json", import.meta.url);
const [id, status, reason = ""] = process.argv.slice(2);
const ok = ["not_started", "in_progress", "done", "blocked"];
if (!ok.includes(status)) throw new Error(`status must be one of ${ok.join(", ")}`);
const data = JSON.parse(readFileSync(file, "utf8"));
const task = data.tasks.find((t) => t.id === id);
if (!task) throw new Error(`no task ${id}`);
Object.assign(task, { status, blocked_reason: reason });
writeFileSync(file, JSON.stringify(data, null, 1) + "\n");
console.log(`${id}: ${status}${reason ? ` (${reason})` : ""}`);
