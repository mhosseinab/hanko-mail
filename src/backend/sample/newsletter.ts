// The Northstar newsletter of frame 27 (41:3818, the layout 41:4069), as authored HTML: a 600 px
// table with a masthead, two remote images (blocked by the mail frame), a link styled as a
// button and a footer with Unsubscribe and "View in browser". Colours are the sender's own.
const P = "margin:0;font-size:15px;line-height:24px;color:#5e5d59";
const H = "margin:0;font-size:16px;line-height:24px;font-weight:600;color:#1f1f1e";
export const NEWSLETTER_HTML = `<table role="presentation" width="600" cellpadding="0" cellspacing="0" style="width:600px;margin:0 auto;border:1px solid #e8e6e1;border-radius:8px;border-collapse:separate;overflow:hidden;background:#ffffff;color:#1f1f1e">
<tr><td style="background:#256ef3;color:#ffffff;padding:20px 32px"><table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr>
<td style="font-size:16px;line-height:24px;font-weight:600;color:#ffffff">Northstar</td>
<td align="right" style="font-size:12px;line-height:18px;color:#ffffff">Product notes · December 2026</td></tr></table></td></tr>
<tr><td><img src="https://images.northstar.example/december/hero.png" width="600" height="200" alt="The new split inbox in Northstar" style="display:block;width:600px;height:200px"></td></tr>
<tr><td style="padding:32px"><table role="presentation" width="100%" cellpadding="0" cellspacing="0">
<tr><td style="padding-bottom:16px"><h1 style="margin:0;font-size:20px;line-height:28px;font-weight:600;color:#1f1f1e">A quieter workspace, a clearer inbox</h1></td></tr>
<tr><td style="padding-bottom:16px"><p style="${P}">December’s release is about attention. Fewer things ask for it, and the things that matter stay where you left them.</p></td></tr>
<tr><td style="padding-bottom:16px"><h2 style="${H}">Pinned mail stays put</h2></td></tr>
<tr><td style="padding-bottom:16px"><p style="${P}">Pin a message and it stays at the top of its folder until you unpin it. Pins sync across your devices and never change the order of the rest of your mail.</p></td></tr>
<tr><td style="padding-bottom:16px"><img src="https://images.northstar.example/december/rules.png" width="536" height="140" alt="" style="display:block;width:536px;height:140px;border-radius:8px"></td></tr>
<tr><td style="padding-bottom:16px"><h2 style="${H}">Rules that explain themselves</h2></td></tr>
<tr><td style="padding-bottom:16px"><p style="${P}">Every rule now reads as a sentence, so you can tell what it does before it runs. Try a rule on the mail you already have before turning it on.</p></td></tr>
<tr><td style="padding-bottom:16px"><a href="https://northstar.example/notes/december-2026" style="display:inline-block;padding:12px 20px;background:#256ef3;color:#ffffff;border-radius:8px;text-decoration:none;font-size:14px;line-height:20px;font-weight:600">Read the full notes</a></td></tr>
<tr><td style="padding-bottom:16px"><h2 style="${H}">Coming in January</h2></td></tr>
<tr><td><p style="${P}">Shared labels for teams, a calmer notification summary and faster search across large mailboxes. We’ll write again when they are ready.</p></td></tr>
</table></td></tr>
<tr><td style="background:#f1f2f4;padding:24px 32px;font-size:12px;line-height:18px">
<p style="margin:0 0 8px;color:#5e5d59">You’re receiving this because you follow Northstar product updates.</p>
<p style="margin:0;color:#1b59cf"><a href="https://northstar.example/unsubscribe?u=alex" style="color:#1b59cf;text-decoration:none">Unsubscribe</a> · <a href="https://northstar.example/view/december-2026" style="color:#1b59cf;text-decoration:none">View in browser</a> · Northstar, 12 Example Street</p></td></tr>
</table>`;
