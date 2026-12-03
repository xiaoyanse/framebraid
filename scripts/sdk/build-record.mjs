import { promises as fs, readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import path from 'node:path';

const libraryNames = JSON.parse(
  readFileSync(new URL('../../sdk/bindings/library-names.json', import.meta.url), 'utf8'),
);

const basePlatforms = {
  windows: 'windows',
  'linux-x64': 'linux',
  'linux-arm64': 'linux',
  'android-arm64': 'android',
};

export function basePlatform(platform) {
  const base = basePlatforms[platform];
  if (!base) throw new Error(`未知构建平台：${platform}`);
  return base;
}

export function sdkDllNames(platform = 'windows') {
  const spec = libraryNames.platforms[basePlatform(platform)];
  return Object.values(libraryNames.libraries).map(
    (library) => spec.prefix + library.stem + spec.extension,
  );
}

// 构建配置来自显式记录并核二进制，不从目录名猜测Release。
export async function verifyBuildRecord(filename, dllDir, platform = 'windows') {
  const record = JSON.parse(await fs.readFile(filename, 'utf8'));
  if (
    record.schemaVersion !== 1 ||
    record.configuration !== 'release' ||
    record.exitCode !== 0 ||
    !/^[a-f0-9]{40}$/.test(record.sourceCommit || '') ||
    !Array.isArray(record.command) ||
    record.command[0] !== 'cargo' ||
    record.command[1] !== 'build' ||
    !record.command.includes('--release') ||
    !record.command.includes('--locked')
  )
    throw new Error('Release构建记录无效：必须是成功的锁定优化构建');
  if (record.platform && record.platform !== platform)
    throw new Error(`Release构建记录平台不符：记录为 ${record.platform}，校验请求为 ${platform}`);
  const libraryWord = platform === 'windows' ? 'DLL' : '共享库';
  const expected = new Set(sdkDllNames(platform));
  if (!Array.isArray(record.binaries) || record.binaries.length !== expected.size)
    throw new Error(`Release构建记录必须包含两份SDK ${libraryWord}`);
  for (const row of record.binaries) {
    if (!expected.delete(row.file) || !/^[a-f0-9]{64}$/.test(row.sha256 || ''))
      throw new Error('Release二进制清单无效');
    const bytes = await fs.readFile(path.join(dllDir, row.file));
    if (
      bytes.length !== row.bytes ||
      createHash('sha256').update(bytes).digest('hex') !== row.sha256
    )
      throw new Error(`Release构建记录与实际${libraryWord}不匹配：${row.file}`);
  }
  return record;
}
