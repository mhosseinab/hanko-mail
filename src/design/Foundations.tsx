import variables from "../../design/figma/variables.json";

// The design's foundations, drawn from the tokens: Figma node 19:1966 on the
// Components page. Shown by the gallery screen; the visual checks compare it.

const hex = (css: string) => variables.colors.find((c) => c.css === css)!.light.toUpperCase();

const swatches: [string, string, string, string][][] = [
  [
    ["19:1972", "Canvas", "--color-canvas", "bg-canvas"],
    ["19:1975", "Surface", "--color-surface", "bg-surface border border-border"],
    ["19:1978", "Text", "--color-primary", "bg-primary"],
    ["19:1981", "Secondary", "--color-secondary", "bg-secondary"],
  ],
  [
    ["19:1985", "Action", "--color-brand", "bg-brand"],
    ["19:1988", "Selected", "--color-selected", "bg-selected"],
    ["19:1991", "AI surface", "--color-ai", "bg-ai"],
    ["19:1994", "AI text", "--color-ai-ink", "bg-ai-ink"],
  ],
  [
    ["19:1998", "Border", "--color-border", "bg-border"],
    ["19:2001", "Success", "--color-success", "bg-success"],
    ["19:2004", "Warning", "--color-warning", "bg-warning"],
    ["19:2007", "Danger", "--color-danger", "bg-danger"],
  ],
];

const typeRows: [string, string, string, string][] = [
  ["19:2013", "Title / 24 · 32 / Semi Bold", "text-title", "A clear, focused workspace"],
  ["19:2016", "Subject / 20 · 28 / Semi Bold", "text-subject", "Launch checklist — final review"],
  ["19:2019", "Heading / 16 · 24 / Semi Bold", "text-heading", "Your next steps"],
  ["19:2022", "Body / 15 · 24 / Regular", "text-body", "Review the open items and send your sign-off."],
  ["19:2025", "UI / 14 · 20 / Regular", "text-ui", "Search mail or ask a question"],
  ["19:2028", "Small / 12 · 18 / Regular", "text-small", "Today, 10:24 · Work account"],
  ["19:2031", "Caption / 11 · 16 / Medium", "text-caption", "ALL ACCOUNTS UP TO DATE"],
];

export function Foundations() {
  return (
    <section data-node="19:1966" className="flex w-[1200px] h-[1024px] flex-col rounded-5 bg-surface p-10 text-primary">
      <h2 data-node="19:1967" className="m-0 w-fit text-title">Foundations</h2>
      <p data-node="19:1968" className="m-0 mt-8 text-body text-secondary">Shared semantic colors, Inter text styles and a compact spacing scale.</p>
      <div className="mt-8 flex flex-col gap-4">
        {swatches.map((row, r) => (
          <div key={r} className="flex gap-4">
            {row.map(([id, name, css, fill], i) => (
              <div key={id} className="flex w-[268px] flex-col gap-2">
                <div data-node={id} className={`h-16 rounded-3 ${fill}`} />
                <span data-node={r === 0 && i === 0 ? "19:1973" : undefined} className="w-fit text-small text-secondary">
                  {name} · {hex(css)}
                </span>
              </div>
            ))}
          </div>
        ))}
      </div>
      <div className="mt-8 flex flex-col gap-[14px]">
        <h3 data-node="19:2010" className="m-0 w-fit text-heading">Type scale / Inter</h3>
        {typeRows.map(([id, label, style, sample]) => (
          <div key={id} className="flex items-center gap-6">
            <span data-node={id === "19:2013" ? "19:2012" : undefined} className="w-[300px] text-small text-secondary">{label}</span>
            <span data-node={id} className={`w-[796px] ${style}`}>{sample}</span>
          </div>
        ))}
      </div>
    </section>
  );
}
