import type { FolderNode } from "./api";

export type TreeRow = {
  key: string;
  path: string;
  name: string;
  depth: number;
  bytes: number;
  /** Share of everything that was counted. */
  percent: number;
  /** null when there is nothing inside to show. */
  open: boolean | null;
  /** Files directly in the folder, plus folders too small to list. */
  loose: boolean;
};

/** The rows on screen: every folder whose parents are all open. */
export function flatten(root: FolderNode, open: ReadonlySet<string>, separator: string): TreeRow[] {
  const rows: TreeRow[] = [];
  const percent = (bytes: number) => (root.bytes > 0 ? (bytes / root.bytes) * 100 : 0);
  const visit = (node: FolderNode, path: string, depth: number) => {
    const isOpen = node.children.length > 0 ? open.has(path) : null;
    const { name, bytes } = node;
    rows.push({ key: path, path, name, depth, bytes, percent: percent(bytes), open: isOpen, loose: false });
    if (!isOpen) return;
    let rest = bytes;
    for (const child of node.children) {
      rest -= child.bytes;
      visit(child, path.endsWith(separator) ? path + child.name : path + separator + child.name, depth + 1);
    }
    if (rest <= 0) return;
    const key = `${path}\0`;
    rows.push({ key, path, name: "", depth: depth + 1, bytes: rest, percent: percent(rest), open: null, loose: true });
  };
  visit(root, root.name, 0);
  return rows;
}

export function parentKey(rows: TreeRow[], index: number): string | null {
  for (let i = index - 1; i >= 0; i--) if (rows[i].depth < rows[index].depth) return rows[i].key;
  return null;
}

const lastSeparator = (path: string) => Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));

export const fileName = (path: string) => path.slice(lastSeparator(path) + 1);

/** Keeps the separator of a root: "C:\" and "/". */
export function folderOf(path: string): string {
  const end = lastSeparator(path);
  return end === path.search(/[\\/]/) ? path.slice(0, end + 1) : path.slice(0, end);
}
