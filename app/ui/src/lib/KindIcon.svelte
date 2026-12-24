<script lang="ts" module>
  // The 14px Lucide icon (1.5px stroke) on every row and card: what a
  // Page or folder is. `kindOf` reads it from a Page's path (and type, when
  // known): plan.md is a plan, tickets/ a ticket, grill/ a round, spec/ a spec.
  export type Kind = "file" | "folder" | "folder-open" | "plan" | "spec" | "ticket" | "round" | "note" | "todo" | "project";

  /** A Page's kind from its type (frontmatter or Card kind) or, failing that, its path. */
  export function kindOf(path: string, type?: string | null): Kind {
    const t = type === "grill" || type === "grill-round" ? "round" : type;
    if (t === "plan" || t === "spec" || t === "ticket" || t === "round") return t;
    if (path === "todo.md" || path.endsWith("/todo.md")) return "todo";
    if (/(^|\/)plan\.md$/.test(path)) return "plan";
    if (/(^|\/)grill\/[^/]+\.md$|round-\d+\.md$/.test(path)) return "round";
    if (/(^|\/)tickets\/[^/]+\.md$|TICK-\d+/.test(path)) return "ticket";
    if (/(^|\/)specs?\/[^/]+\.md$|SPEC-\d+/.test(path)) return "spec";
    if (/^(notes|[iI]nbox)\//.test(path)) return "note";
    return "file";
  }

  /** How a kind reads as a label (a Board card's head). */
  export const KIND_LABELS: Record<Kind, string> = {
    file: "Page",
    folder: "Folder",
    "folder-open": "Folder",
    plan: "Plan",
    spec: "Spec",
    ticket: "Ticket",
    round: "Round",
    note: "Note",
    todo: "Todo",
    project: "Project",
  };
</script>

<script lang="ts">
  import ClipboardList from "@lucide/svelte/icons/clipboard-list";
  import File from "@lucide/svelte/icons/file";
  import FileText from "@lucide/svelte/icons/file-text";
  import Flame from "@lucide/svelte/icons/flame";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderKanban from "@lucide/svelte/icons/folder-kanban";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import ListTodo from "@lucide/svelte/icons/list-todo";
  import Notebook from "@lucide/svelte/icons/notebook";
  import Ticket from "@lucide/svelte/icons/ticket";

  interface Props {
    kind: Kind;
    size?: number;
    class?: string;
  }

  let { kind, size = 14, class: cls = "" }: Props = $props();

  const ICONS = {
    file: File,
    folder: Folder,
    "folder-open": FolderOpen,
    plan: ClipboardList,
    spec: FileText,
    ticket: Ticket,
    round: Flame,
    note: Notebook,
    todo: ListTodo,
    project: FolderKanban,
  } as const;
  const Icon = $derived(ICONS[kind]);
</script>

<Icon {size} strokeWidth={1.5} class="kind-icon kind-{kind} shrink-0 {cls}" aria-hidden="true" />
