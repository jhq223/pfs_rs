# pfs_rs

`pfs_rs` is a high-performance tool written in Rust for packing and unpacking Artemis Engine archive files (`.pfs`). 

`pfs_rs` 是一个使用 Rust 编写的高性能工具，用于解包和打包 Artemis 引擎资源存档（`.pfs`）。

---

## Features | 功能特性

- **Full Format Support**: Supports Artemis PFS Version 2, 6, and 8.
- **V8 Encryption**: Correctly implements the SHA1-based XOR key generation used in the latest Artemis Engine versions.
- **Patch Mechanism**: Supports multi-volume/patch files (`root.pfs.000`, `root.pfs.001`, etc.) with correct priority handling.
- **PS Vita Optimized**: 
  - Uses Windows-style backslashes (`\`) for path indexing.
  - Implements deterministic sorting (root-first) to ensure engine compatibility.
- **High Performance**: Built with Rust for safety and speed.

- **完整的格式支持**: 支持 Artemis PFS 版本 2, 6 和 8。
- **V8 加密支持**: 正确实现了最新 Artemis 引擎版本中使用的基于 SHA1 的 XOR 密钥生成。
- **补丁机制支持**: 支持多卷补丁文件（`root.pfs.000`，`root.pfs.001` 等），并具有正确的优先级处理。
- **PS Vita 优化**:
  - 在路径索引中使用 Windows 风格的反斜杠 (`\`)。
  - 实现了确定性排序（根目录优先），确保引擎兼容性。
- **高性能**: 基于 Rust 构建，兼顾安全与速度。

---

## Installation | 安装

Make sure you have [Rust and Cargo](https://rustup.rs/) installed.
确保你已经安装了 [Rust 和 Cargo](https://rustup.rs/)。

```bash
git clone https://github.com/yourusername/pfs_rs
cd pfs_rs
cargo build --release
```

The binary will be located at `target/release/pfs_rs`.
二进制文件将位于 `target/release/pfs_rs`。

---

## Usage | 使用方法

### Unpack | 解包
To unpack a PFS archive (it will automatically detect associated `.000`, `.001` patches):
解包 PFS 存档（工具将自动检测并合并相关的 `.000`, `.001` 补丁）：

```bash
./pfs_rs unpack <path_to_pfs_file>
# Example: ./pfs_rs unpack ux0:/app/JHQG00001/root.pfs
```

### Pack | 打包
To pack a directory into a PFS archive:
将文件夹打包为 PFS 存档：

```bash
./pfs_rs pack <input_directory> <output_pfs_path>
# Example: ./pfs_rs pack ./extracted_files ./repacked/root.pfs
```

---

## License | 开源协议

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
本项目基于 MIT 协议开源 - 详见 [LICENSE](LICENSE) 文件。

## Acknowledgments | 致谢

- Inspired by [pfs_upk](https://github.com/nextgal/pfs_upk).
- Dedicated to the PS Vita modding community.