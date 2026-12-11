// R1-1 AC2: each of the 33 design icons renders.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Icon, ICON_NAMES } from "./Icon";

describe("Icon", () => {
  it("knows the 33 names of the design", () => expect(ICON_NAMES).toHaveLength(33));
  it.each(ICON_NAMES)("renders %s as an svg", (name) => {
    const html = renderToStaticMarkup(<Icon name={name} size={20} />);
    expect(html).toContain(`data-icon="${name}"`);
    expect(html).toMatch(/<svg[^>]*width="20"/);
  });
});
