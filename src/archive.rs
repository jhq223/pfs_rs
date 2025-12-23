use anyhow::{Context, Result, bail};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use glob::glob;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::crypto::Crypto;
use crate::utils::{self, FileEntry};

const MAGIC: &[u8; 2] = b"pf";
const SUPPORTED_VERSIONS: &[u8] = b"862";
const MAX_VOLUME_SIZE: u64 = 2 * 1024 * 1024 * 1024; // 2GB

#[derive(Debug, Clone)]
struct ArtemisEntry {
    #[allow(dead_code)]
    path: String,
    offset: u32,
    size: u32,
    source_archive: PathBuf,
}

pub struct PfsUnpacker;

impl PfsUnpacker {
    pub fn execute(base_path_str: &str) -> Result<()> {
        let base_path = Path::new(base_path_str);
        if !base_path.exists() {
            bail!("文件不存在: {}", base_path_str);
        }

        // 1. 扫描分卷
        let archives = Self::scan_archives(base_path)?;
        if archives.is_empty() {
            bail!("未找到有效的 PFS 档案");
        }
        println!("检测到 {} 个档案分卷。", archives.len());

        // 2. 读取索引
        let file_map = Self::build_file_map(&archives)?;
        if file_map.is_empty() {
            println!("警告: 索引为空，没有找到任何文件。");
            return Ok(());
        }
        println!("索引读取完成，准备解包 {} 个文件。", file_map.len());

        // 3. 准备输出
        let output_root = base_path
            .parent()
            .unwrap_or(Path::new("."))
            .join(base_path.file_stem().unwrap());
        fs::create_dir_all(&output_root)?;
        println!("输出目录: {:?}", output_root);

        // 4. 解包
        let pb = ProgressBar::new(file_map.len() as u64);
        pb.set_style(ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")?
            .progress_chars("#>-"));

        let mut archive_keys: HashMap<PathBuf, [u8; 20]> = HashMap::new();

        // 排序以保证解包顺序一致
        let mut sorted_files: Vec<_> = file_map.into_iter().collect();
        sorted_files.sort_by(|a, b| a.0.cmp(&b.0));

        for (vfs_path, entry) in sorted_files {
            pb.set_message(vfs_path.clone());

            let clean_vfs = vfs_path.replace('\\', "/");
            let target_path = output_root.join(Path::new(&clean_vfs));

            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }

            if !archive_keys.contains_key(&entry.source_archive) {
                let key = Self::read_archive_key(&entry.source_archive)
                    .with_context(|| format!("无法计算档案 Key: {:?}", entry.source_archive))?;
                archive_keys.insert(entry.source_archive.clone(), key);
            }
            let key = archive_keys.get(&entry.source_archive).unwrap();

            Self::extract_file(&entry, key, &target_path)
                .with_context(|| format!("提取文件失败: {}", vfs_path))?;

            pb.inc(1);
        }

        pb.finish_with_message("解包完成");
        Ok(())
    }

    fn scan_archives(base_path: &Path) -> Result<Vec<(PathBuf, u32)>> {
        let mut archives = Vec::new();
        archives.push((base_path.to_path_buf(), 0));

        let file_stem = base_path.file_name().unwrap().to_str().unwrap();
        let parent = base_path.parent().unwrap_or(Path::new("."));
        let pattern = parent.join(format!("{}.*", file_stem));

        if let Some(str_pattern) = pattern.to_str() {
            for path in (glob(str_pattern)?).flatten() {
                if path == base_path {
                    continue;
                }
                if let Some(ext) = path.extension().and_then(|s| s.to_str())
                    && let Ok(num) = ext.parse::<u32>()
                {
                    archives.push((path, num + 1));
                }
            }
        }
        archives.sort_by_key(|k| k.1);
        Ok(archives)
    }

    fn build_file_map(archives: &[(PathBuf, u32)]) -> Result<HashMap<String, ArtemisEntry>> {
        let mut file_map = HashMap::new();

        for (path, _priority) in archives {
            let mut f = File::open(path).with_context(|| format!("打开文件失败: {:?}", path))?;

            // Header Check (11 bytes)
            let mut magic = [0u8; 2];
            if f.read_exact(&mut magic).is_err() || &magic != MAGIC {
                continue;
            }

            let version = f.read_u8()?;
            if !SUPPORTED_VERSIONS.contains(&version) {
                continue;
            }

            let _index_size = f.read_u32::<LittleEndian>()?;
            let file_count = f.read_u32::<LittleEndian>()?;

            if file_count > 10_000_000 {
                continue;
            }

            for _ in 0..file_count {
                let path_len = f.read_u32::<LittleEndian>()?;
                if path_len > 4096 {
                    bail!("文件 {:?} 路径长度异常", path);
                }

                let mut path_buf = vec![0u8; path_len as usize];
                f.read_exact(&mut path_buf)?;
                let vfs_path = String::from_utf8_lossy(&path_buf).to_string();

                let _reserved = f.read_u32::<LittleEndian>()?;
                let offset = f.read_u32::<LittleEndian>()?;
                let size = f.read_u32::<LittleEndian>()?;

                file_map.insert(
                    vfs_path.clone(),
                    ArtemisEntry {
                        path: vfs_path,
                        offset,
                        size,
                        source_archive: path.clone(),
                    },
                );
            }
        }
        Ok(file_map)
    }

    // fn read_archive_key(path: &Path) -> Result<[u8; 20]> {
    //     let mut f = File::open(path)?;
    //     f.seek(SeekFrom::Start(2))?;
    //     let version = f.read_u8()?;
    //     if version != b'8' {
    //         return Ok([0u8; 20]);
    //     }

    //     f.seek(SeekFrom::Start(3))?;
    //     let index_size = f.read_u32::<LittleEndian>()?;

    //     // Key 计算区域从 offset 7 (FileCount) 开始，长度为 index_size
    //     f.seek(SeekFrom::Start(7))?;
    //     let mut buffer = vec![0u8; index_size as usize];
    //     f.read_exact(&mut buffer)?;

    //     Ok(Crypto::generate_key(&buffer))
    // }

    fn read_archive_key(path: &Path) -> Result<[u8; 20]> {
        let mut f = File::open(path)?;
        let mut header = [0u8; 11];
        f.read_exact(&mut header)?;

        if &header[0..2] != b"pf" || header[2] != b'8' {
            return Ok([0u8; 20]);
        }

        // 从 header 中直接解析
        let index_size = u32::from_le_bytes(header[3..7].try_into()?);

        // C++ 逻辑：SHA1 从 FileCount (offset 7) 开始，读取 index_size 长度
        // 注意：这意味着它会读取 FileCount(4) + Payload(index_size - 4)
        f.seek(SeekFrom::Start(7))?;
        let mut buffer = vec![0u8; index_size as usize];
        f.read_exact(&mut buffer)?;

        Ok(Crypto::generate_key(&buffer))
    }

    fn extract_file(entry: &ArtemisEntry, key: &[u8], target: &Path) -> Result<()> {
        let mut f = File::open(&entry.source_archive)?;
        f.seek(SeekFrom::Start(entry.offset as u64))?;
        let mut data = vec![0u8; entry.size as usize];
        f.read_exact(&mut data)?;
        if key != [0u8; 20] {
            Crypto::xor_crypt(&mut data, key);
        }
        let mut out = File::create(target)?;
        out.write_all(&data)?;
        Ok(())
    }
}

pub struct PfsPacker;

impl PfsPacker {
    pub fn execute(input_dir: &str, output_path: &str) -> Result<()> {
        let root = Path::new(input_dir);
        let out_base = Path::new(output_path);

        if !root.exists() {
            bail!("输入文件夹不存在");
        }

        let spinner = ProgressBar::new_spinner();
        spinner.set_style(ProgressStyle::default_spinner().template("{spinner:.green} {msg}")?);
        spinner.set_message("正在扫描文件...");

        let files = utils::scan_directory(root)?;
        let total_bytes: u64 = files.iter().map(|f| f.size).sum();

        spinner.finish_with_message(format!("扫描完成: {} 个文件", files.len()));

        let multi_pb = MultiProgress::new();
        let pb = multi_pb.add(ProgressBar::new(total_bytes));
        pb.set_style(ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}) {msg}")?
            .progress_chars("#>-"));

        let mut current_batch = Vec::new();
        let mut current_batch_size: u64 = 0;
        let mut volume_index = 0;
        const ESTIMATED_INDEX_OVERHEAD: u64 = 256;

        for file in files {
            let file_cost = file.size + ESTIMATED_INDEX_OVERHEAD;
            if current_batch_size + file_cost > MAX_VOLUME_SIZE && !current_batch.is_empty() {
                Self::write_volume(out_base, volume_index, &current_batch, &pb)?;
                volume_index += 1;
                current_batch.clear();
                current_batch_size = 0;
            }
            current_batch_size += file_cost;
            current_batch.push(file);
        }

        if !current_batch.is_empty() {
            Self::write_volume(out_base, volume_index, &current_batch, &pb)?;
        }

        pb.finish_with_message("打包完成");
        Ok(())
    }

    fn write_volume(
        base_path: &Path,
        vol_idx: i32,
        files: &[FileEntry],
        pb: &ProgressBar,
    ) -> Result<()> {
        // 1. 确定文件名
        let out_filename = if vol_idx == 0 {
            base_path.to_path_buf() // root.pfs
        } else {
            let mut name = base_path.file_name().unwrap().to_os_string();
            name.push(format!(".{:03}", vol_idx - 1)); // .000, .001...
            base_path.with_file_name(name)
        };

        // 2. 构建 Payload
        let mut payload = Vec::new();
        let mut entry_info = Vec::new();

        // 预计算所有 Entry 的相对位置
        for f in files {
            let path_bytes = f.vfs_path.as_bytes();
            payload.write_u32::<LittleEndian>(path_bytes.len() as u32)?;
            payload.write_all(path_bytes)?;

            // 记录 Reserved 字段在 Payload 中的起始位置
            // 注意：C++ 的 file.position 指向 Reserved 字段
            let pos_of_reserved = payload.len() as u32;
            entry_info.push(pos_of_reserved);

            payload.write_u32::<LittleEndian>(0)?; // Reserved
            payload.write_u32::<LittleEndian>(0)?; // Offset (占位)
            payload.write_u32::<LittleEndian>(f.size as u32)?;
        }

        // 记录 Offset Table 的位置
        let pos_offset_table = payload.len() as u32 + 4; // +4 因为要算上 FileCount

        // 写入 Offset Table
        payload.write_u32::<LittleEndian>(files.len() as u32 + 1)?;
        for pos in entry_info {
            // C++: posOffset = file.position - posIndexStart
            // posIndexStart 是 FileCount 的位置。
            // 所以相对偏移 = Reserved在Payload中的位置 + 4
            payload.write_u32::<LittleEndian>(pos + 4)?;
            payload.write_u32::<LittleEndian>(0)?;
        }
        payload.write_u64::<LittleEndian>(0)?; // EOF
        payload.write_u32::<LittleEndian>(pos_offset_table)?; // Table Pos

        // 最终补偿：V8 引擎计算补丁时多算的 4 字节
        let final_index_size = 4 + payload.len() as u32;

        // 3. 修正：回填真正的文件 Offset
        // 第一个文件开始于：Header(11字节) + Payload
        let mut current_data_offset = 11 + payload.len() as u32;
        let mut cursor = 0;
        for f in files {
            let path_len = f.vfs_path.len();
            // 寻址到该 Entry 的 Offset 字段：PathLen(4) + Path(N) + Reserved(4)
            let offset_field_pos = cursor + 4 + path_len + 4;
            let mut part = &mut payload[offset_field_pos..offset_field_pos + 4];
            part.write_u32::<LittleEndian>(current_data_offset)?;

            current_data_offset += f.size as u32;
            cursor += 4 + path_len + 12; // 移动到下一个 Entry
        }

        // 4. 计算 SHA1 Key (FileCount + Payload)
        let mut sha1_data = Vec::with_capacity(final_index_size as usize);
        sha1_data.write_u32::<LittleEndian>(files.len() as u32)?;
        sha1_data.write_all(&payload)?;
        let key = Crypto::generate_key(&sha1_data);

        // 5. 写入磁盘
        let mut out = File::create(out_filename)?;
        out.write_all(b"pf8")?;
        out.write_u32::<LittleEndian>(final_index_size)?;
        out.write_u32::<LittleEndian>(files.len() as u32)?;
        out.write_all(&payload)?;

        for f in files {
            let mut data = fs::read(&f.local_path)?;
            Crypto::xor_crypt(&mut data, &key);
            out.write_all(&data)?;
            pb.inc(f.size);
        }
        Ok(())
    }
}
