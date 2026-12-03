import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, promises as fs } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { sdkDllNames, verifyBuildRecord } from './build-record.mjs';

const root = path.resolve(import.meta.dirname, '../..');
const v087Record = path.join(root, '.local/release/v0.8.7/build-record.json');
const v087DllDir = path.join(root, '.local/build/v0.8.7/release');

function validHead(platform) {
  return {
    schemaVersion: 1,
    configuration: 'release',
    exitCode: 0,
    sourceCommit: 'a'.repeat(40),
    command: ['cargo', 'build', '--release', '--locked'],
    ...(platform ? { platform } : {}),
  };
}

async function writeRecord(directory, record) {
  const filename = path.join(directory, 'record.json');
  await fs.writeFile(filename, JSON.stringify(record));
  return filename;
}

test('三平台库名映射与未知平台报错', () => {
  assert.deepEqual(sdkDllNames(), ['am_camera.dll', 'am_vision.dll']);
  assert.deepEqual(sdkDllNames('windows'), ['am_camera.dll', 'am_vision.dll']);
  for (const platform of ['linux-x64', 'linux-arm64', 'android-arm64'])
    assert.deepEqual(sdkDllNames(platform), ['libam_camera.so', 'libam_vision.so']);
  assert.throws(() => sdkDllNames('darwin'), /未知构建平台/);
});

test('Windows 实物构建记录通过默认平台校验', { skip: !existsSync(v087Record) || !existsSync(v087DllDir) ? '缺少 v0.8.7 实物记录或 DLL 目录' : false }, async () => {
  const record = await verifyBuildRecord(v087Record, v087DllDir);
  assert.equal(record.schemaVersion, 1);
  assert.equal(record.binaries.length, 2);
  assert.equal(typeof record.sourceCommit, 'string');
});

test('缺字段的构建记录报错', async () => {
  const directory = await fs.mkdtemp(path.join(root, '.local/tests/build-record-'));
  try {
    const filename = await writeRecord(directory, {
      schemaVersion: 1,
      configuration: 'release',
      exitCode: 0,
    });
    await assert.rejects(verifyBuildRecord(filename, directory), /锁定优化构建/);
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('记录平台字段与校验平台不一致时报错', async () => {
  const directory = await fs.mkdtemp(path.join(root, '.local/tests/build-record-'));
  try {
    const filename = await writeRecord(directory, validHead('linux-arm64'));
    await assert.rejects(
      verifyBuildRecord(filename, directory),
      { message: 'Release构建记录平台不符：记录为 linux-arm64，校验请求为 windows' },
    );
    await assert.rejects(
      verifyBuildRecord(filename, directory, 'linux-x64'),
      /平台不符/,
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('Windows 缺二进制清单时错误文案保留 DLL 字样', async () => {
  const directory = await fs.mkdtemp(path.join(root, '.local/tests/build-record-'));
  try {
    const filename = await writeRecord(directory, { ...validHead(), binaries: [] });
    await assert.rejects(
      verifyBuildRecord(filename, directory),
      { message: 'Release构建记录必须包含两份SDK DLL' },
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('Linux 平台记录按共享库名全链路校验通过', async () => {
  const directory = await fs.mkdtemp(path.join(root, '.local/tests/build-record-'));
  try {
    const files = {
      'libam_camera.so': Buffer.from('camera-release-bytes'),
      'libam_vision.so': Buffer.from('vision-release-bytes'),
    };
    for (const [name, bytes] of Object.entries(files))
      await fs.writeFile(path.join(directory, name), bytes);
    const filename = await writeRecord(directory, {
      ...validHead('linux-x64'),
      targetTriple: 'x86_64-unknown-linux-gnu',
      toolchain: { glibcVersion: 'ldd (GNU libc) 2.36' },
      binaries: Object.entries(files).map(([file, bytes]) => ({
        file,
        bytes: bytes.length,
        sha256: createHash('sha256').update(bytes).digest('hex'),
      })),
    });
    const verified = await verifyBuildRecord(filename, directory, 'linux-x64');
    assert.equal(verified.platform, 'linux-x64');
    await assert.rejects(
      verifyBuildRecord(filename, directory, 'linux-arm64'),
      { message: 'Release构建记录平台不符：记录为 linux-x64，校验请求为 linux-arm64' },
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('Linux 平台错误文案使用共享库字样', async () => {
  const directory = await fs.mkdtemp(path.join(root, '.local/tests/build-record-'));
  try {
    const filename = await writeRecord(directory, { ...validHead('linux-arm64'), binaries: [] });
    await assert.rejects(
      verifyBuildRecord(filename, directory, 'linux-arm64'),
      { message: 'Release构建记录必须包含两份SDK 共享库' },
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});
