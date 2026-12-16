// Saved AI providers (setting "ai_providers", the one in use in "ai_provider"). The one in use is
// whatever ai_server, ai_model and ai_thinking say, so requests read them as before; its stored
// copy is brought up to date when the user switches away. Each key stays in the system keychain.

export interface AiProvider {
  id: string;
  name: string;
  server: string;
  model: string;
  /** "on", "plan" or "off", as the setting ai_thinking takes it. */
  thinking: string;
}

/** The name a provider gets from its address when the user gave none. */
export function hostName(server: string): string {
  try {
    return new URL(server).hostname;
  } catch {
    return server;
  }
}

function saved(settings: Record<string, string>): AiProvider[] {
  try {
    const list: unknown = JSON.parse(settings.ai_providers ?? "[]");
    return Array.isArray(list) ? list.filter((p): p is AiProvider => typeof p?.id === "string" && typeof p.server === "string") : [];
  } catch {
    return [];
  }
}

/** The id of the provider in use, or "" when none is set up. */
export function activeProvider(settings: Record<string, string>): string {
  const list = saved(settings);
  if (list.length === 0) return settings.ai_server?.trim() ? "p1" : "";
  return list.some((p) => p.id === settings.ai_provider) ? settings.ai_provider : list[0].id;
}

/** Every saved provider, the one in use as the live settings have it. A model set up before
 * providers existed is the first one. */
export function providers(settings: Record<string, string>): AiProvider[] {
  const live = { server: settings.ai_server ?? "", model: settings.ai_model ?? "", thinking: settings.ai_thinking ?? "on" };
  const list = saved(settings);
  if (list.length === 0) return live.server.trim() ? [{ id: "p1", name: hostName(live.server), ...live }] : [];
  const active = activeProvider(settings);
  return list.map((p) => (p.id === active ? { ...p, ...live } : p));
}

/** An id no provider had: one past the highest. */
export function newProviderId(list: { id: string }[]): string {
  return `p${Math.max(0, ...list.map((p) => Number(p.id.slice(1)) || 0)) + 1}`;
}
