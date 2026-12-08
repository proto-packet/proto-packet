import assert from 'node:assert/strict';
import { test } from 'node:test';
import { MAX_LEVELS } from 'proto-packet';
import { Chain, Expression, Node, Tree } from '../src/boxing.ts';
import { Vine } from '../src/levels/messages.ts';
import { Branch, Pot } from '../src/levels/structs.ts';
import { Fruit } from '../src/levels/variants.ts';
import { throwsReason } from './support.ts';

/** Gets a chain of `count` nodes. */
function nodes(count: number): Node {
  let node: Node = { value: 0, next: undefined };
  for (let index: number = 1; index < count; index++) {
    node = { value: index, next: node };
  }
  return node;
}

/** Gets a branch of `count` branches, each holding the next. */
function branches(count: number): Branch {
  let branch: Branch | undefined = undefined;
  for (let index: number = 0; index < count; index++) {
    branch = {
      leaf: undefined,
      twig: undefined,
      bud: undefined,
      pair: undefined,
      buds: [],
      labels: new Map(),
      next: branch,
    };
  }
  assert.ok(branch !== undefined);
  return branch;
}

/** Gets a vine of `count` vines, each holding the next. */
function vines(count: number): Vine {
  let vine: Vine = {};
  for (let index: number = 1; index < count; index++) {
    vine = { length: index, next: vine };
  }
  return vine;
}

/** Gets a fruit of `count` fruits, each holding the next. */
function fruits(count: number): Fruit {
  let fruit: Fruit = { case: 'Seed', value: 0 };
  for (let index: number = 1; index < count; index++) {
    fruit = { case: 'Inner', value: fruit };
  }
  return fruit;
}

test('values nest at most 64 levels', (): void => {
  assert.equal(MAX_LEVELS, 64);
  const cases: [
    string,
    (count: number) => unknown,
    {
      encode(value: never): Uint8Array;
      decode(bytes: Uint8Array): unknown;
      toJson(value: never): string;
      fromJson(text: string): unknown;
    },
  ][] = [
    ['node', nodes, Node],
    ['branch', branches, Branch],
    ['vine', vines, Vine],
    ['fruit', fruits, Fruit],
  ];
  for (const [name, make, type] of cases) {
    const deepest: never = make(MAX_LEVELS) as never;
    const bytes: Uint8Array = type.encode(deepest);
    assert.deepEqual(type.decode(bytes), deepest, name);
    assert.deepEqual(type.fromJson(type.toJson(deepest)), deepest, name);
    throwsReason(() => type.encode(make(MAX_LEVELS + 1) as never), 'NestedTooDeep');
  }
});

test('reading a value that nests too deep fails', (): void => {
  const deepest: Uint8Array = Node.encode(nodes(MAX_LEVELS));
  const json: string = Node.toJson(nodes(MAX_LEVELS));
  const tooDeep: Uint8Array = Uint8Array.of(...Node.encode({ value: 1, next: undefined }).slice(0, 4), 0, ...deepest);
  tooDeep.set([1], 4);
  throwsReason(() => Node.decode(tooDeep), 'NestedTooDeep');
  throwsReason(() => Node.fromJson(`{"value":1,"next":${json}}`), 'NestedTooDeep');
  throwsReason(() => Vine.fromJson('{"next":'.repeat(MAX_LEVELS) + '{}' + '}'.repeat(MAX_LEVELS)), 'NestedTooDeep');
  throwsReason(
    () => Fruit.fromJson('{"Inner":'.repeat(MAX_LEVELS) + '{"Seed":1}' + '}'.repeat(MAX_LEVELS)),
    'NestedTooDeep',
  );
});

test('lists, arrays & maps are not levels', (): void => {
  const pot: Pot = { bud: { leaf: undefined }, buds: [{ leaf: { value: 1 } }] };
  assert.deepEqual(Pot.decode(Pot.encode(pot)), pot);
  let expression: Expression = { case: 'Number', value: 1n };
  for (let index: number = 1; index < MAX_LEVELS; index++) {
    expression = { case: 'All', value: [expression] };
  }
  assert.deepEqual(Expression.decode(Expression.encode(expression)), expression);
  throwsReason(() => Expression.encode({ case: 'Pair', value: [expression, expression] }), 'NestedTooDeep');
});

test('boxed values that hold themselves', (): void => {
  const tree: Tree = { value: 1, left: { value: 2 }, right: { right: { value: 3 } } };
  assert.deepEqual(Tree.decode(Tree.encode(tree)), tree);
  const chain: Chain = {
    case: 'Next',
    value: { value: 1, rest: { case: 'Next', value: { value: 2, rest: { case: 'End' } } } },
  };
  assert.deepEqual(Chain.decode(Chain.encode(chain)), chain);
  assert.equal(Chain.toJson(chain), '{"Next":{"value":1,"rest":{"Next":{"value":2,"rest":"End"}}}}');
});
