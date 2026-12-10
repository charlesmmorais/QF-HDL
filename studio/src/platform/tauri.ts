import { invoke } from "@tauri-apps/api/core";

import type { FileFilter, FileSystemPort, OpenedFile } from "./files";

export class TauriFiles implements FileSystemPort {
  open(filters: FileFilter[]): Promise<OpenedFile | null> {
    return invoke<OpenedFile | null>("open_file", { filters: filters.map((f) => [f.name, f.extensions]) });
  }
  save(text: string, options: { path?: string; suggestedName: string }): Promise<string | null> {
    return invoke<string | null>("save_file", { text, path: options.path ?? null, suggestedName: options.suggestedName });
  }
}
