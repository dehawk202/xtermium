// Tab groups: session tabs kept together in the strip behind a header with a name, a colour and an
// icon (App.svelte). A tab names its group by id; a group's tabs always stand side by side.

export type TabGroup = { id: string; name: string; color: string; icon: string; /** Folded to its header. */ shut: boolean };

/** The first group's colour, then the ones later groups take, at random. */
const FIRST = "#FFC20E";
const NEXT = ["#4fb86a", "#5c8df0", "#ec6a6a"];
export const GROUP_ICON = "folder";

/** A new group: the first free "Group1", "Group2"…, in amber, or if a group wears that, in green,
 *  blue or red, one no group has while there is one. */
export function newGroup(have: TabGroup[], id: string, random = Math.random): TabGroup {
  let n = 1;
  while (have.some((g) => g.name === `Group${n}`)) n++;
  const free = (c: string) => !have.some((g) => g.color.toLowerCase() === c.toLowerCase());
  const left = NEXT.filter(free);
  const pool = free(FIRST) ? [FIRST] : left.length ? left : NEXT;
  return { id, name: `Group${n}`, color: pool[Math.floor(random() * pool.length)], icon: GROUP_ICON, shut: false };
}

type Grouped = { key: number; group?: string };

/** The tabs with each group's side by side, where its first one is; everything else as it was. */
export function arrange<T extends Grouped>(tabs: T[]): T[] {
  const done = new Set<string>();
  return tabs.flatMap((t) => {
    if (!t.group) return [t];
    if (done.has(t.group)) return [];
    done.add(t.group);
    return tabs.filter((x) => x.group === t.group);
  });
}

/** The group tab `key` is in once dropped before `strip[at]` (its length: at the end): the one it
 *  lands inside of, or its own while it stays next to it. */
export function groupAt(strip: Grouped[], key: number, at: number): string | undefined {
  const own = strip.find((t) => t.key === key)?.group;
  const before = strip.slice(0, at).filter((t) => t.key !== key).at(-1)?.group;
  const after = strip.slice(at).find((t) => t.key !== key)?.group;
  if (before && before === after) return before;
  return own && (before === own || after === own) ? own : undefined;
}

/** What a drop at `x` does on a tab from `left` to `right`: its middle half groups the two, its ends
 *  take the place before or after it. */
export function dropPart(x: number, left: number, right: number): "before" | "into" | "after" {
  const at = (x - left) / (right - left);
  return at < 0.25 ? "before" : at > 0.75 ? "after" : "into";
}
