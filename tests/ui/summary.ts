// Prints one line per screen test: pass, fail, skipped (task) or to do.
import type { Reporter, TestCase, TestResult } from "@playwright/test/reporter";

export default class Summary implements Reporter {
  private lines: string[] = [];
  onTestEnd(test: TestCase, result: TestResult) {
    const why = test.annotations.find((a) => a.type === "skip")?.description ?? "";
    const status = result.status === "skipped" ? (why.startsWith("to do") ? "to do" : `skipped ${why}`) : result.status === "passed" ? "pass" : "FAIL";
    // Calendar specs run once per time-zone project: name the project so the two runs differ.
    const project = test.parent.project()?.name;
    const title = project ? `${test.title} [${project}]` : test.title;
    this.lines.push(`${title.padEnd(36)} ${status}`);
  }
  onEnd() {
    console.log(this.lines.join("\n"));
  }
}
