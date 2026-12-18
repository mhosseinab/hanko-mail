/** A refused password or lost grant needs attention. A failed access token can be renewed. */
export function needsSignIn(message: string | null | undefined): boolean {
  if (!message) return false;
  return /sign in again|no longer accepts the saved sign-in|invalid_grant/i.test(message)
    || /did not accept the sign-in(\.|: NO \[AUTHENTICATIONFAILED\])/i.test(message)
    || /did not accept the browser sign-in: expired/i.test(message);
}
