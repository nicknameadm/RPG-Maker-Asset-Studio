import test from 'node:test';
import assert from 'node:assert/strict';
import { applyEngineSnapshot, applyQueueDelta, EMPTY_SNAPSHOT } from '../src/lib/engineState.ts';

function makeQueue(id, revision, overrides = {}) {
  return {
    id,
    name: id,
    source: '',
    mode: 'encrypt',
    targetVersion: 'mv',
    outputMode: 'folder',
    fileScope: 'encrypted',
    keyMasked: '',
    hasKey: false,
    keyProvided: false,
    outputPath: null,
    usesDefaultOutput: false,
    status: 'running',
    total: 10,
    processed: 0,
    failed: 0,
    errors: [],
    revision,
    scanning: false,
    ...overrides,
  };
}

test('增量事件只替换目标队列，其余队列保持引用不变', () => {
  const base = {
    ...EMPTY_SNAPSHOT,
    revision: 5,
    queues: [makeQueue('a', 4), makeQueue('b', 5)],
  };
  const { state: next, outcome } = applyQueueDelta(base, {
    revision: 6,
    queueId: 'a',
    delta: {
      revision: 6,
      status: 'running',
      total: 10,
      processed: 3,
      failed: 0,
      errors: null,
      scanning: false,
    },
  });
  assert.equal(outcome, 'applied');
  assert.equal(next.revision, 6);
  assert.equal(next.queues[1], base.queues[1], '未变化的队列必须复用原对象');
  assert.equal(next.queues[0].processed, 3);
  assert.equal(next.queues[0].revision, 6);
  assert.deepEqual(next.queues[0].errors, []);
});

test('过期或重复的增量事件被丢弃', () => {
  const base = { ...EMPTY_SNAPSHOT, revision: 10, queues: [makeQueue('a', 10, { processed: 4 })] };
  const delta = {
    revision: 9,
    status: 'running',
    total: 10,
    processed: 1,
    failed: 0,
    errors: null,
    scanning: false,
  };
  const older = applyQueueDelta(base, { revision: 9, queueId: 'a', delta });
  assert.equal(older.outcome, 'stale');
  assert.equal(older.state, base);
  const equal = applyQueueDelta(base, { revision: 10, queueId: 'a', delta });
  assert.equal(equal.outcome, 'stale');
  assert.equal(equal.state, base);
});

test('errors 为 null 时保留既有错误列表，非 null 时整体替换', () => {
  const base = {
    ...EMPTY_SNAPSHOT,
    revision: 2,
    queues: [makeQueue('a', 2, { processed: 1, errors: ['old'] })],
  };
  const keep = applyQueueDelta(base, {
    revision: 3,
    queueId: 'a',
    delta: {
      revision: 3,
      status: 'paused',
      total: 10,
      processed: 2,
      failed: 0,
      errors: null,
      scanning: false,
    },
  }).state;
  assert.deepEqual(keep.queues[0].errors, ['old']);
  assert.equal(keep.queues[0].status, 'paused');

  const replace = applyQueueDelta(keep, {
    revision: 4,
    queueId: 'a',
    delta: {
      revision: 4,
      status: 'ready',
      total: 10,
      processed: 0,
      failed: 1,
      errors: ['boom'],
      scanning: false,
    },
  }).state;
  assert.deepEqual(replace.queues[0].errors, ['boom']);
});

test('未知队列的增量事件返回原快照', () => {
  const base = { ...EMPTY_SNAPSHOT, revision: 1, queues: [makeQueue('a', 1)] };
  const result = applyQueueDelta(base, {
    revision: 2,
    queueId: 'missing',
    delta: {
      revision: 2,
      status: 'ready',
      total: 0,
      processed: 0,
      failed: 0,
      errors: null,
      scanning: false,
    },
  });
  assert.equal(result.outcome, 'missing');
  assert.equal(result.state, base);
});

test('乱序到达的旧快照不会覆盖较新的进度', () => {
  const current = { ...EMPTY_SNAPSHOT, revision: 8, queues: [makeQueue('a', 8, { processed: 7 })] };
  const stale = { ...EMPTY_SNAPSHOT, revision: 6, queues: [makeQueue('a', 6, { processed: 1 })] };
  assert.equal(applyEngineSnapshot(current, stale), current);

  const newer = { ...current, revision: 9 };
  assert.equal(applyEngineSnapshot(current, newer), newer);
});
