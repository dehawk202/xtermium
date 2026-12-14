import assert from "node:assert/strict";
import test from "node:test";
import { arrange, dropPart, groupAt, newGroup, type TabGroup } from "./groups.ts";

const tabs = (s: string) => s.split(" ").map((x) => ({ key: +x.replace(/\D/g, ""), group: x.replace(/\d/g, "") || undefined }));
const shown = (l: { key: number }[]) => l.map((t) => t.key).join(" ");

test("new groups: names count up, the first is amber, later ones take a free colour", () => {
  const have: TabGroup[] = [];
  for (let i = 0; i < 5; i++) have.push(newGroup(have, String(i), () => 0.99));
  assert.deepEqual(have.map((g) => g.name), ["Group1", "Group2", "Group3", "Group4", "Group5"]);
  assert.equal(have[0].color, "#FFC20E");
  assert.equal(new Set(have.slice(0, 4).map((g) => g.color)).size, 4, "no colour twice while one is free");
  assert.equal(newGroup([have[1]], "x").name, "Group1", "a free number is used again");
});

test("a group's tabs stand side by side, the rest keeps its order", () => {
  assert.equal(shown(arrange(tabs("1 2a 3 4a 5b 6 7b"))), "1 2 4 3 5 7 6");
});

test("a dropped tab joins the group it lands inside of, keeps its own beside it, else leaves", () => {
  const strip = tabs("1 2a 3a 4 5b");
  assert.equal(groupAt(strip, 1, 2), "a", "between two of a");
  assert.equal(groupAt(strip, 4, 1), undefined, "before the group is outside it");
  assert.equal(groupAt(strip, 2, 3), "a", "the last of its own group is still in it");
  assert.equal(groupAt(strip, 2, 5), undefined, "dragged away, it leaves");
  assert.equal(groupAt(strip, 5, 0), undefined);
});

test("a tab's middle groups, its ends reorder", () => {
  assert.deepEqual([105, 150, 195].map((x) => dropPart(x, 100, 200)), ["before", "into", "after"]);
});
