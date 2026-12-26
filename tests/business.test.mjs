import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('前端项目把队列控制交给 Rust command，而不是在组件中复制状态规则', async () => {
  const source = read('../src/api.ts');
  const queueCard = read('../src/components/QueueCard.tsx');
  const engine = read('../src/hooks/useEngine.ts');
  const dragDrop = read('../src/hooks/useDragDrop.ts');
  assert.match(source, /pause_queue/);
  assert.match(source, /globalStart/);
  assert.match(source, /queue-progress/);
  assert.match(source, /engine-state/);
  assert.match(source, /globalResume/);
  assert.match(source, /clear_queues/);
  assert.match(source, /targetVersion: TargetVersion/);
  // 快照只带密钥掩码与版本号，进度事件只带增量字段，完整密钥按需读取。
  assert.match(source, /keyMasked: string; hasKey: boolean; keyProvided: boolean; outputPath: string \| null/);
  assert.match(source, /export interface QueueDelta/);
  assert.match(source, /export interface ProgressEvent \{ revision: number; queueId: string; delta: QueueDelta; file\?: string; \}/);
  assert.match(source, /invoke<string>\('get_queue_key'/);
  assert.doesNotMatch(source, /fileScope: FileScope; key: string;/);
  assert.match(queueCard, /props\.queue\.mode === 'encrypt'/);
  assert.match(queueCard, /props\.queue\.targetVersion\.toUpperCase\(\)/);
  assert.match(queueCard, /props\.queue\.hasKey \? .*props\.t\.keyAvailable/);
  assert.match(queueCard, /await props\.onLoadKey\(props\.queue\.id\)/);
  assert.doesNotMatch(queueCard, /queue\.key\b/);
  assert.match(queueCard, /props\.queue\.fileScope === 'all'/);
  assert.match(queueCard, /props\.queue\.outputPath/);
  assert.match(queueCard, /props\.onPickOutput/);
  assert.match(queueCard, /props\.onEditKey/);
  assert.match(source, /update_queue_settings/);
  assert.match(source, /set_output_path/);
  assert.match(engine, /addSources/);
  assert.match(engine, /api\.state\(\)/);
  assert.match(engine, /api\.onEngineState/);
  assert.match(engine, /applyQueueDelta/);
  assert.match(engine, /applyEngineSnapshot/);
  assert.match(engine, /api\.getQueueKey/);
  assert.match(engine, /paused \? api\.globalPause\(\) : api\.globalResume\(\)/);
  assert.match(engine, /api\.clearQueues\(\)/);
  assert.match(dragDrop, /onDragDropEvent/);
});

test('UI 使用 Solid 编写：组件不解构 props，队列列表按 id 复用卡片', () => {
  const pkg = JSON.parse(read('../package.json'));
  assert.ok(pkg.dependencies['solid-js'], '依赖中应包含 solid-js');
  assert.ok(pkg.devDependencies['@solidjs/vite-plugin'], '开发依赖中应包含 @solidjs/vite-plugin');
  assert.equal(pkg.dependencies.react, undefined);
  assert.equal(pkg.dependencies['react-dom'], undefined);

  const componentDir = new URL('../src/components/', import.meta.url);
  const files = [
    new URL('../src/App.tsx', import.meta.url),
    new URL('../src/icons.tsx', import.meta.url),
    ...readdirSync(componentDir).filter((name) => name.endsWith('.tsx')).map((name) => new URL(name, componentDir)),
  ];

  for (const file of files) {
    const code = readFileSync(file, 'utf8');
    const label = file.pathname.split('/src/')[1] ?? file.pathname;
    assert.doesNotMatch(code, /from ['"]react['"]/, `${label} 不应再引用 React`);
    assert.doesNotMatch(code, /use(State|Effect|Memo|Callback|Ref)\(/, `${label} 不应残留 React Hook`);
    // 解构 props 会切断 Solid 的 getter 追踪，所有组件都必须通过 props 对象访问。
    assert.doesNotMatch(code, /function\s+\w+\s*\(\s*\{/, `${label} 的组件参数不应解构 props`);
  }

  const queuePanel = read('../src/components/QueuePanel.tsx');
  const queueCard = read('../src/components/QueueCard.tsx');
  const app = read('../src/App.tsx');
  assert.match(queuePanel, /<For each=\{props\.queues\} keyed=\{\(queue\) => queue\.id\}>/);
  assert.match(queuePanel, /<QueueCard[\s\S]*?queue=\{queue\(\)\}/);
  assert.doesNotMatch(queueCard, /\bmemo\(/);
  assert.doesNotMatch(queueCard, /\.map\(/);
  assert.match(queueCard, /createSignal/);
  assert.match(queueCard, /createMemo/);
  assert.match(app, /useDragDrop\(addPaths\)/);
  assert.match(app, /createMemo\(\(\) => summarizeProgress\(snapshot\(\)\.queues\)\)/);
  assert.match(read('../src/hooks/useDragDrop.ts'), /onSettled\(/);
  assert.match(read('../src/index.tsx'), /render\(\(\) => <App \/>, document\.getElementById\('root'\)!\)/);
});
