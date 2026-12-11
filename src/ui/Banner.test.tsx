import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Banner } from "./Banner";

describe("Banner", () => {
  it("an error shows the alert circle and a warning the alert triangle", () => {
    expect(renderToStaticMarkup(<Banner tone="danger" title="Couldn’t sign in" text="refused" />)).toContain('data-icon="alert-circle"');
    expect(renderToStaticMarkup(<Banner tone="warning" title="Offline" text="later" />)).toContain('data-icon="alert-triangle"');
  });
});
