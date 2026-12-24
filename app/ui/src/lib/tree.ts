// The file tree's shape, built from the Space's sorted Page paths.

export interface Folder {
  kind: "folder";
  name: string;
  /** Space-relative folder path, e.g. `plans/v1`. */
  path: string;
  children: Node[];
}

export interface PageNode {
  kind: "page";
  /** The file name without `.md`. */
  name: string;
  /** Space-relative Page path, e.g. `plans/v1/plan.md`. */
  path: string;
}

export type Node = Folder | PageNode;

/** Folders first, then Pages, each sorted by name (case-insensitive). */
export function buildTree(paths: string[]): Node[] {
  const root: Folder = { kind: "folder", name: "", path: "", children: [] };
  for (const path of paths) {
    const parts = path.split("/");
    let folder = root;
    parts.slice(0, -1).forEach((part, i) => {
      let next = folder.children.find(
        (c): c is Folder => c.kind === "folder" && c.name === part,
      );
      if (!next) {
        next = { kind: "folder", name: part, path: parts.slice(0, i + 1).join("/"), children: [] };
        folder.children.push(next);
      }
      folder = next;
    });
    folder.children.push({ kind: "page", name: parts[parts.length - 1].replace(/\.md$/, ""), path });
  }
  sort(root);
  return root.children;
}

function sort(folder: Folder): void {
  folder.children.sort((a, b) =>
    a.kind !== b.kind
      ? a.kind === "folder"
        ? -1
        : 1
      : a.name.localeCompare(b.name, undefined, { sensitivity: "base" }),
  );
  folder.children.forEach((c) => c.kind === "folder" && sort(c));
}
