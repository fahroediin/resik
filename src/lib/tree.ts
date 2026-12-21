import type { AnalysisReport, FolderNode } from "./api";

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

/** A path joined to a folder, keeping a root's own separator: "C:\\" + "Users". */
const join = (folder: string, name: string, separator: string) =>
  folder.endsWith(separator) ? folder + name : folder + separator + name;

/**
 * The report once `path` went to the Recycle Bin or Trash: the folder leaves the tree, every
 * folder above it shrinks, and large files and node_modules inside it leave their lists.
 * Windows paths ("\\") are compared without case.
 */
export function withoutPath(
  report: AnalysisReport,
  path: string,
  separator: string,
): { report: AnalysisReport; bytes: number; nodeModulesBytes: number } {
  const fold = (s: string) => (separator === "\\" ? s.toLowerCase() : s);
  const gone = fold(path.endsWith(separator) ? path.slice(0, -1) : path);
  const inside = (other: string) => {
    const o = fold(other);
    return o === gone || o.startsWith(gone + separator);
  };
  const { tree, summary } = report;

  // The names from the root down to the item; null when it is not under this root.
  const root = fold(tree.name);
  const rest = gone === root.replace(/[\\/]$/, "") ? null : gone.startsWith(root) ? gone.slice(root.length) : null;
  const names = rest === null ? null : rest.split(separator).filter(Boolean);

  let node: FolderNode | undefined = tree;
  for (const name of names ?? []) node = node?.children.find((c) => fold(c.name) === name);
  const modules = report.nodeModules.filter((p) => inside(join(p.path, "node_modules", separator)));
  const file = summary.bigFiles.find((f) => fold(f.path) === gone);
  const bytes = node && names?.length ? node.bytes : (file?.bytes ?? modules.reduce((sum, p) => sum + p.bytes, 0));
  const nodeModulesBytes = modules.reduce((sum, p) => sum + p.bytes, 0);

  const shrink = (folder: FolderNode, depth: number): FolderNode => {
    if (!names || depth >= names.length) return folder;
    const children = folder.children
      .filter((c) => !(depth === names.length - 1 && fold(c.name) === names[depth]))
      .map((c) => (fold(c.name) === names[depth] ? shrink(c, depth + 1) : c));
    return { ...folder, bytes: Math.max(0, folder.bytes - bytes), children };
  };
  const topRoot = summary.root;
  const next: AnalysisReport = {
    ...report,
    tree: names ? shrink(tree, 0) : tree,
    nodeModules: report.nodeModules.filter((p) => !modules.includes(p)),
    summary: {
      ...summary,
      counted: Math.max(0, summary.counted - bytes),
      nodeModulesBytes: Math.max(0, summary.nodeModulesBytes - nodeModulesBytes),
      bigFiles: summary.bigFiles.filter((f) => !inside(f.path)),
      topFolders: summary.topFolders.flatMap((f) => {
        const at = join(topRoot, f.name, separator);
        if (inside(at)) return [];
        return gone.startsWith(fold(at) + separator) ? [{ ...f, bytes: Math.max(0, f.bytes - bytes) }] : [f];
      }),
    },
  };
  return { report: next, bytes, nodeModulesBytes };
}
