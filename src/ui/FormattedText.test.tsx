// @vitest-environment jsdom
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { FormattedText } from "./FormattedText";

const shown = (html: string) => {
  const box = document.createElement("div");
  box.innerHTML = renderToStaticMarkup(<FormattedText html={html} split={(text) => text.split(/\s*\[(\d+)\]/).map((part, i) => (i % 2 ? Number(part) : part))} onCite={() => {}} />);
  return box;
};

it("keeps paragraphs, lists and tables, and makes its numbers buttons", () => {
  const box = shown("<p>Paid <strong>twice</strong>. [2]</p><ul><li>May</li></ul><table><tbody>\n<tr><td>3 May</td></tr></tbody></table>");
  expect(box.querySelector("p strong")?.textContent).toBe("twice");
  expect(box.querySelector("ul > li")?.textContent).toBe("May");
  expect(box.querySelector("table td")?.textContent).toBe("3 May");
  expect(box.querySelector("button")?.getAttribute("aria-label")).toBe("Source 2");
});

it("shows the words of any other element, and none of what it does", () => {
  const box = shown('<p onclick="x()" style="color:red">See <a href="https://bad.example">this</a><img src="https://bad.example/p.png"></p><script>x()</script><style>p{}</style>');
  expect(box.textContent).toBe("See this");
  expect(box.querySelector("a, img, script, style, [onclick], [style]")).toBeNull();
});
