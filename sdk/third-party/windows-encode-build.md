# Windows x64 encoding runtime · Windows x64 编码档

This local candidate uses shared FFmpeg 303510f9d1 and a separate x264 build 164. The MSYS2 x264 build 165 binary is not interchangeable. Preserve both source archives, the two Python files, windows-encode-source.json and the licenses directory together. The package is for evaluation only.

本地编码档包含 FFmpeg 和 x264 的对应原始源码，使用 GPL-2.0-or-later 配置。两个源码包均未打补丁。源码包、Python 构建脚本和配方、构建记录、许可文本须配套保留。不能将另一套 MSYS2 x264 DLL 改名后替换。

## Rebuild / 重建

Use Windows x64, Python 3.12 or later and the MSYS2 MINGW64 compiler, binutils and pkgconf. See windows-encode-source.json for compiler packages and recorded hashes. From the extracted sources directory run the following with a new output directory.

在 Windows x64 使用 Python 3.12 或以上版本和 MSYS2 MINGW64 的 GCC、binutils、pkgconf。编译器包版本和原件摘要见 windows-encode-source.json。进入解压后的 sources 目录，使用新建的独立输出路径。

```powershell
python -B build-ffmpeg-runtime.py --msys-root C:\msys64 --source-archive .\ffmpeg-303510f9d1.tar.gz --x264-source .\x264-c24e06c2e184345ceb33eb20a15d1024d9fd3497.tar.gz --output-root C:\build\framebraid-encode --jobs 6
```

The script checks archive hashes and downloads pinned NASM, make and diffutils if absent from the output tools directory. It builds x264 first, then FFmpeg against its import library. It writes the DLLs to runtime and records the actual imports and hashes in build-record.json. Local build paths, tool versions and PE timestamps may affect binary hashes. Do not replace the reference hashes automatically.

脚本核对源码摘要。若输出目录的 tools 子目录缺少工具归档，脚本按固定来源下载并核对 NASM、make 和 diffutils。先构建 x264，再链接 FFmpeg。运行库输出到 runtime，实际依赖和摘要写入 build-record.json。重建环境与时间戳可能影响二进制摘要，必须单独评审差异。
