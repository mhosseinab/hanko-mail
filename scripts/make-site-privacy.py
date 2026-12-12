#!/usr/bin/env python3
"""Build site/privacy/index.html from PRIVACY.md.

The privacy policy Google reviews (https://hankomail.app/privacy/) must say what
PRIVACY.md says, so the page is generated from it rather than kept by hand.
It handles the Markdown PRIVACY.md uses: headings, paragraphs, bullet lists,
tables, **bold**, `code` and [links](url).

  scripts/make-site-privacy.py           write the page
  scripts/make-site-privacy.py --check   fail if the page is out of date
"""
import html
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "PRIVACY.md"
TARGET = ROOT / "site" / "privacy" / "index.html"

PAGE = """<!doctype html>
<!-- Generated from PRIVACY.md by scripts/make-site-privacy.py. Do not edit by hand. -->
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Privacy policy · HankoMail</title>
<meta name="description" content="How HankoMail, a desktop mail program, accesses, uses, stores and shares your data, including Google user data.">
<link rel="icon" href="/assets/logo.svg" type="image/svg+xml">
<link rel="stylesheet" href="/assets/site.css">
</head>
<body>
<header class="top">
  <a class="brand" href="/"><img src="/assets/logo.svg" alt="" width="32" height="32"> HankoMail</a>
  <nav><a href="/#download">Download</a><a href="/privacy/" aria-current="page">Privacy</a><a href="/terms/">Terms</a><a href="https://github.com/mhosseinab/hanko-mail">GitHub</a></nav>
</header>
<main class="doc">
{body}
</main>
<footer class="bottom">
  <p>HankoMail is free software under the <a href="https://github.com/mhosseinab/hanko-mail/blob/main/LICENSE">GPL-3.0-or-later</a>. <a href="/privacy/">Privacy policy</a> · <a href="/terms/">Terms of use</a> · <a href="https://github.com/mhosseinab/hanko-mail/issues">Contact</a></p>
</footer>
</body>
</html>
"""


def inline(text: str) -> str:
    """Escape text, then turn `code`, **bold** and [links](url) into HTML."""
    parts = re.split(r"(`[^`]*`)", text)
    out = []
    for part in parts:
        if part.startswith("`") and part.endswith("`") and len(part) > 1:
            out.append("<code>" + html.escape(part[1:-1]) + "</code>")
            continue
        s = html.escape(part, quote=False)
        s = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", s)
        s = re.sub(
            r"\[([^\]]+)\]\(([^)\s]+)\)",
            lambda m: '<a href="{}">{}</a>'.format(html.escape(m.group(2)), m.group(1)),
            s,
        )
        out.append(s)
    return "".join(out)


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def cells(line: str) -> list[str]:
    return [c.strip() for c in line.strip().strip("|").split("|")]


def convert(markdown: str) -> str:
    lines = markdown.splitlines()
    out: list[str] = []
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        heading = re.match(r"(#{1,6}) (.*)", line)
        if heading:
            level = len(heading.group(1))
            title = heading.group(2).strip()
            if level == 1:
                title = "Privacy policy"
            out.append(f'<h{level} id="{slug(title)}">{inline(title)}</h{level}>')
            i += 1
            continue
        if line.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            head, body = cells(rows[0]), [cells(r) for r in rows[2:]]
            out.append("<div class=\"table\"><table>")
            out.append("<thead><tr>" + "".join(f"<th>{inline(c)}</th>" for c in head) + "</tr></thead>")
            out.append("<tbody>")
            for row in body:
                out.append("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in row) + "</tr>")
            out.append("</tbody></table></div>")
            continue
        if line.startswith("- "):
            out.append("<ul>")
            while i < len(lines) and lines[i].startswith("- "):
                out.append(f"<li>{inline(lines[i][2:].strip())}</li>")
                i += 1
            out.append("</ul>")
            continue
        para = []
        while i < len(lines) and lines[i].strip() and not re.match(r"(#{1,6} |\||- )", lines[i]):
            para.append(lines[i].strip())
            i += 1
        out.append(f"<p>{inline(' '.join(para))}</p>")
    return "\n".join(out)


def build() -> str:
    markdown = SOURCE.read_text(encoding="utf-8")
    # The note about keeping the two in step is for maintainers, not readers.
    markdown = re.sub(r"^This policy is also published at .*\n", "", markdown, flags=re.M)
    return PAGE.format(body=convert(markdown))


def main() -> int:
    page = build()
    if "--check" in sys.argv[1:]:
        if not TARGET.exists() or TARGET.read_text(encoding="utf-8") != page:
            print(f"{TARGET.relative_to(ROOT)} is out of date: run scripts/make-site-privacy.py", file=sys.stderr)
            return 1
        return 0
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_text(page, encoding="utf-8")
    print(f"wrote {TARGET.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
