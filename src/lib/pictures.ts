// Pictures put in the text of a message being written.

/** Pictures in the writer's text (data: addresses) as parts of the message: `cid:` in the HTML. */
export function inlinePictures(html: string): { html: string; images: { cid: string; dataUrl: string }[] } {
  const images: { cid: string; dataUrl: string }[] = [];
  const out = html.replace(/(<img\b[^>]*\bsrc=")(data:image\/[a-z+.-]+;base64,[A-Za-z0-9+/=]+)(")/gi, (_, a: string, url: string, b: string) => {
    const cid = `image${images.length + 1}.hankomail`;
    images.push({ cid, dataUrl: url });
    return `${a}cid:${cid}${b}`;
  });
  return { html: out, images };
}
