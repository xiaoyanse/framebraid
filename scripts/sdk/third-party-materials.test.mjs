import assert from 'node:assert/strict';
import { promises as fs } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { verifyThirdPartyMaterials } from './third-party-materials.mjs';

const root = path.resolve(import.meta.dirname, '../..');

async function writeFixtureLock(directory, binaries) {
  const base = path.join(directory, 'sdk', 'third-party');
  await fs.mkdir(base, { recursive: true });
  const lock = {
    schemaVersion: 1,
    scope: 'test fixture',
    artifacts: [],
    texts: [],
    binaries,
    sourceClosure: {
      ffmpegStaticDependencies: 'incomplete-not-authorized-for-external-distribution',
    },
  };
  await fs.writeFile(path.join(base, 'materials-lock.json'), JSON.stringify(lock), 'utf8');
}

async function fixtureRepository(binaries) {
  const directory = await fs.mkdtemp(path.join(root, '.local', 'tests', 'third-party-materials-'));
  await writeFixtureLock(directory, binaries);
  return directory;
}

test('verification-only 条目跳过实件对账并写建议性注记（同组去重）', async () => {
  const binaries = [
    {
      group: 'onnxruntime-directml',
      file: 'onnxruntime.dll',
      sha256: 'a'.repeat(64),
      artifact: 'fixture',
      packagingScope: 'verification-only',
    },
    {
      group: 'onnxruntime-directml',
      file: 'DirectML.dll',
      sha256: 'b'.repeat(64),
      artifact: 'fixture',
      packagingScope: 'verification-only',
    },
  ];
  const directory = await fixtureRepository(binaries);
  try {
    const result = await verifyThirdPartyMaterials(directory, null, new Map(), null);
    const note = '候选包未含 onnxruntime-directml 组（验证专用登记）';
    assert.equal(result.gaps.filter((gap) => gap === note).length, 1);
    assert.ok(result.advisoryGaps.includes(note));
    assert.ok(result.gaps.some((gap) => gap.includes('FFmpeg 静态集成第三方组件')));
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('packagingScope 未知字段值直接拒绝', async () => {
  const binaries = [
    {
      group: 'onnxruntime-cpu',
      file: 'onnxruntime.dll',
      sha256: 'c'.repeat(64),
      artifact: 'fixture',
      packagingScope: 'bundled',
    },
  ];
  const directory = await fixtureRepository(binaries);
  try {
    await assert.rejects(
      verifyThirdPartyMaterials(directory, null, new Map(), null),
      /packagingScope 字段值超出受控枚举：onnxruntime-cpu\/onnxruntime\.dll/,
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('缺省（无 packagingScope）条目仍强制实件对账', async () => {
  const binaries = [
    {
      group: 'onnxruntime-cpu',
      file: 'onnxruntime.dll',
      sha256: 'd'.repeat(64),
      artifact: 'fixture',
    },
  ];
  const directory = await fixtureRepository(binaries);
  try {
    await assert.rejects(
      verifyThirdPartyMaterials(directory, null, new Map(), null),
      /第三方运行库与固定发行材料不匹配：onnxruntime-cpu\/onnxruntime\.dll/,
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});
