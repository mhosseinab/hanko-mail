# Google and Microsoft sign-in setup

HankoMail signs in to Gmail and Outlook through the browser, using OAuth 2.0
authorization code with PKCE. To do that it needs a client registered with each
provider. This page explains how to register one, how to give it to HankoMail,
and what the providers require before others can use it.

## Where HankoMail finds the client

For each provider, HankoMail uses the first one of these it finds
(`src-tauri/src/sessions.rs`, `oauth_config`):

1. **A client entered in the app:** Settings → Accounts → Sign-in setup. It is
   stored in the local settings database under `google_client_id`,
   `google_client_secret` and `microsoft_client_id`.
2. **A client built into the binary:** read at compile time from these
   environment variables:

   | Variable                         | Provider  | Required                                      |
   | -------------------------------- | --------- | --------------------------------------------- |
   | `HANKOMAIL_GOOGLE_CLIENT_ID`     | Google    | yes                                           |
   | `HANKOMAIL_GOOGLE_CLIENT_SECRET` | Google    | yes: Google refuses the exchange without it   |
   | `HANKOMAIL_MICROSOFT_CLIENT_ID`  | Microsoft | yes (Microsoft needs no secret)               |

   Blank values count as unset. A build with the Google ID but no secret has no
   built-in Google sign-in.

If neither is present, sign-in stops and asks the user to enter a client in
Settings.

## Google (Gmail)

1. In [Google Cloud Console](https://console.cloud.google.com/), create or pick
   a project.
2. **APIs & Services → Library:** enable the **Gmail API**.
3. **OAuth consent screen:** set it up as *External* (or *Internal* for a Google
   Workspace organisation). Add the scopes `https://mail.google.com/`, `openid`,
   `email` and `profile`: the last three give HankoMail the account's address and
   name, so the user never types them. While the app is in *Testing*, add each Google
   account that will sign in as a test user.
4. **Credentials → Create credentials → OAuth client ID**, with application
   type **Desktop app**.
5. Copy the client ID and the client secret.

No redirect URI needs registering. Desktop clients accept the loopback address,
and HankoMail listens on `http://127.0.0.1:<random port>` for the reply.

The secret of a desktop client is not confidential: it ships inside the app, and
PKCE protects the exchange. Even so, keep it out of the repository and pass it
in at build time.

## Microsoft (Outlook, Microsoft 365)

1. In the [Azure portal](https://portal.azure.com/), go to **Microsoft Entra ID →
   App registrations → New registration**.
2. **Supported account types:** *Accounts in any organizational directory and
   personal Microsoft accounts*. HankoMail signs in through the `common`
   endpoint.
3. **Authentication → Add a platform → Mobile and desktop applications:** add
   the redirect URI `http://localhost`. Microsoft accepts any port for
   `localhost`, and HankoMail picks a random one.
4. **API permissions → Add a permission → APIs my organization uses → Office 365
   Exchange Online** (delegated), add:
   - `IMAP.AccessAsUser.All`
   - `SMTP.Send`

   Also add `offline_access`, `openid`, `email` and `profile` (delegated,
   Microsoft Graph).
5. Copy the **Application (client) ID**. No secret is needed.

## Using the client

**For yourself or for testing:** start HankoMail, open Settings → Accounts →
Sign-in setup and paste the client. No rebuild is needed.

**Built into a build**, so that users configure nothing:

```sh
HANKOMAIL_GOOGLE_CLIENT_ID=… \
HANKOMAIL_GOOGLE_CLIENT_SECRET=… \
HANKOMAIL_MICROSOFT_CLIENT_ID=… \
pnpm tauri build    # or: pnpm tauri dev
```

The values are compiled in, so changing them takes a new build. In CI, store
them as secrets. A pull request from a fork gets no secrets, so its build has no
built-in sign-in, and that is expected.

## Before others can use it

Credentials alone do not grant access. Each provider has its own approval
process.

- **Google:** `https://mail.google.com/` is a *restricted* scope. In *Testing*
  mode, only listed test users can sign in, and Google expires their refresh
  tokens after 7 days. To publish to everyone, the app has to pass Google's
  OAuth verification, including the restricted-scope security assessment.
- **Microsoft:** personal accounts can sign in straight away. Work or school
  tenants may answer "needs admin approval": an administrator grants consent
  once, or the user enters a client registered in their own tenant. Some
  tenants turn off SMTP AUTH, which HankoMail uses to send mail.

## Website for Google's review

Google's verification needs a homepage and a privacy policy on a domain the
project owns, verified in Search Console as a Domain property (DNS). HankoMail's
are in `site/`, published at `https://hankomail.app` by
`.github/workflows/pages.yml`:

| Page | Source | What Google checks |
| --- | --- | --- |
| `https://hankomail.app/` | `site/index.html` | Names the app as on the consent screen, says what it does, explains why it asks for Gmail access, links the privacy policy |
| `https://hankomail.app/privacy/` | built from `PRIVACY.md` | Says what Google data is accessed, used, stored and shared; carries the Limited Use statement |
| `https://hankomail.app/terms/` | `site/terms/index.html` | Optional terms of use |

The privacy page is generated: after changing `PRIVACY.md`, run
`scripts/make-site-privacy.py` and commit both. The workflow refuses to publish
a privacy page that no longer matches. Whatever `PRIVACY.md` lists as requested
scopes must stay equal to what `src-tauri/src/oauth/config.rs` asks for.

One-time setup:

1. **Settings → Pages:** set *Source* to *GitHub Actions*, then *Custom domain*
   to `hankomail.app`. Verify the domain for GitHub Pages first, in the
   account's Settings → Pages.
2. **DNS at the registrar:** `A` records for `@` to `185.199.108.153`,
   `185.199.109.153`, `185.199.110.153` and `185.199.111.153`; `AAAA` records to
   `2606:50c0:8000::153` through `2606:50c0:8003::153`; `CNAME www` to
   `mhosseinab.github.io`. Turn on *Enforce HTTPS* once the certificate is issued.
3. **Search Console,** signed in as an Owner of the Cloud project: add a
   *Domain* property for `hankomail.app` and verify it with its TXT record.
4. **Google Auth Platform → Branding:** homepage `https://hankomail.app/`,
   privacy policy `https://hankomail.app/privacy/`, terms
   `https://hankomail.app/terms/`, authorized domain `hankomail.app`.

## Testing

1. Enter the client in Settings, or build with the variables above.
2. Add a Gmail or Outlook account. The browser opens the provider's sign-in
   page, and after you consent the browser tab tells you to go back to
   HankoMail.
3. Check that mail loads and that a test message sends.

Refresh tokens are stored in the system keyring and access tokens stay in
memory. To start over, remove the account in Settings.

### Common errors

| Message                                             | Cause                                                             |
| --------------------------------------------------- | ----------------------------------------------------------------- |
| "Enter your Google client ID in Settings…"          | No Google client entered or built in, or the build has no secret |
| "This copy of HankoMail has no Microsoft client ID" | No Microsoft client entered or built in                           |
| Google `access_denied` / "app not verified"         | The account is not a test user, or the app is unverified         |
| Google `invalid_client`                             | The client is not a *Desktop app*, or the secret is wrong        |
| Microsoft `AADSTS50011` (redirect mismatch)         | `http://localhost` is not registered as a desktop redirect URI    |
| Microsoft "needs admin approval"                    | The tenant blocks user consent; ask an administrator             |
