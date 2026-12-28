import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const read = (path) => readFileSync(new URL(path, root), 'utf8');

test('应用版本只维护 package.json，其余位置引用或由工具生成', () => {
  const pkg = JSON.parse(read('package.json'));
  const tauri = JSON.parse(read('src-tauri/tauri.conf.json'));
  const lock = JSON.parse(read('package-lock.json'));

  assert.match(pkg.version, /^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/);
  assert.equal(tauri.version, '../package.json');
  assert.equal(lock.version, pkg.version);
  assert.equal(lock.packages[''].version, pkg.version);

  const cargo = read('src-tauri/Cargo.toml');
  const packageSection = cargo.match(/^\[package\]\r?\n([\s\S]*?)(?=^\[)/m)?.[1] ?? '';
  assert.ok(packageSection.includes('name = "rpgmaker-workshop"'));
  assert.doesNotMatch(packageSection, /^version\s*=/m);

  assert.match(read('src-tauri/build.rs'), /rerun-if-changed=\.\.\/package\.json/);
  const workflow = read('.github/workflows/release.yml');
  assert.match(workflow, /ref:\s*master/);
  assert.doesNotMatch(workflow, /"v\$version"\s+-ne\s+\$tag/);
  assert.match(workflow, /default:\s*latest/);
  assert.match(workflow, /gh release upload \$tag .*--clobber/);
});
