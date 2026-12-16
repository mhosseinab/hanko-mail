// The interface to the engine's templates: reusable messages the composer inserts. Part of
// Backend (api.ts).
import type { SavedTemplate } from "../types";

interface TemplatesApi {
  listTemplates(): Promise<SavedTemplate[]>;
  /** Creates (id 0) or updates a template; the engine cleans its HTML. Resolves with its id. */
  saveTemplate(template: SavedTemplate): Promise<number>;
  deleteTemplate(id: number): Promise<void>;
}

// Part of everything the interface asks of the engine; declared here, so api.ts stays within its size.
declare module "./api" {
  interface Backend extends TemplatesApi {}
}
