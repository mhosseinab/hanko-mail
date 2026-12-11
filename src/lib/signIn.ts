/** True when a sync error says the server refused the account's sign-in (the Account attention state).
 * Matches the engine's own words in src-tauri/src/imap.rs and oauth.rs. */
export function needsSignIn(message: string | null | undefined): boolean {
  return !!message && /did not accept the (browser )?sign-in|sign in again|refresh token|invalid_grant/i.test(message);
}
