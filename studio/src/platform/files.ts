// File access as the UI sees it. Desktop: native dialogs in Rust (no general
// file system permission). Web: file input and download.

export interface OpenedFile {
  name: string;
  /** Absolute path on desktop; absent in the browser. */
  path?: string;
  text: string;
}

export interface FileFilter {
  name: string;
  extensions: string[];
}

export interface FileSystemPort {
  open(filters: FileFilter[]): Promise<OpenedFile | null>;
  /** Save to `path` when given (desktop), else ask. Returns where it went. */
  save(text: string, options: { path?: string; suggestedName: string }): Promise<string | null>;
}

export class BrowserFiles implements FileSystemPort {
  open(filters: FileFilter[]): Promise<OpenedFile | null> {
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = filters.flatMap((f) => f.extensions.map((e) => `.${e}`)).join(",");
      input.onchange = async () => {
        const file = input.files?.[0];
        resolve(file ? { name: file.name, text: await file.text() } : null);
      };
      input.oncancel = () => resolve(null);
      input.click();
    });
  }

  async save(text: string, options: { suggestedName: string }): Promise<string | null> {
    const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = options.suggestedName;
    a.click();
    URL.revokeObjectURL(url);
    return options.suggestedName;
  }
}

export async function createFiles(): Promise<FileSystemPort> {
  if (__QF_TARGET__ === "desktop" && typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    const { TauriFiles } = await import("./tauri");
    return new TauriFiles();
  }
  return new BrowserFiles();
}
