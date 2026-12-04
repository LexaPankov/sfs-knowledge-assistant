use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};
use calamine::{Data, Reader, Xlsx, open_workbook};
use quick_xml::Reader as XmlReader;
use quick_xml::events::Event;
use serde::Serialize;
use serde_json::Value;
use sfs_product_assistant::models::{
    BoundingBox, DocumentChunk, PageRegion, TableBlock, TableCell, TableProvenance,
};
use zip::ZipArchive;

#[derive(Default, Serialize)]
struct IngestReport {
    supported_files: usize,
    indexed_chunks: usize,
    empty_files: usize,
    failed_files: usize,
    skipped_images: usize,
    skipped_other: usize,
}

fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().ok_or_else(|| {
        anyhow::anyhow!("usage: cargo run --release --bin ingest -- <corpus-dir> [chunks.jsonl]")
    })?);
    let output = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "storage/sfs_chunks.jsonl".into()),
    );
    if args.next().is_some() {
        bail!("too many arguments; expected corpus directory and optional output JSONL");
    }
    if !root.is_dir() {
        bail!("corpus directory does not exist: {}", root.display());
    }

    let docling = env::var_os("DOCLING_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docling-rs"));
    let tokenizer = env::var_os("CHUNK_TOKENIZER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("storage/tools/qwen3-tokenizer.json"));
    if !tokenizer.is_file() {
        bail!("chunk tokenizer not found: {}", tokenizer.display());
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let file = File::create(&output).with_context(|| format!("creating {}", output.display()))?;
    let mut writer = BufWriter::new(file);
    let mut paths = Vec::new();
    collect_files(&root, &mut paths)?;
    paths.sort();

    let temp_root = env::temp_dir().join("sfs-docling-ingest");
    fs::create_dir_all(&temp_root)?;
    let mut report = IngestReport::default();

    for (file_number, path) in paths.iter().enumerate() {
        let extension = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if extension == "jpg" || extension == "jpeg" || extension == "png" {
            report.skipped_images += 1;
            continue;
        }
        if !matches!(
            extension.as_str(),
            "pdf" | "xlsx" | "docx" | "pptx" | "txt" | "srt"
        ) {
            report.skipped_other += 1;
            continue;
        }
        let relative = path.strip_prefix(&root).unwrap_or(path);
        if relative.file_name().and_then(|x| x.to_str()) == Some("DISCLAIMER_READ_FIRST.txt") {
            report.skipped_other += 1;
            continue;
        }

        report.supported_files += 1;
        if extension == "xlsx" {
            let parsed = parse_xlsx(path, relative)?;
            if parsed.is_empty() {
                report.empty_files += 1;
            }
            for chunk in parsed {
                serde_json::to_writer(&mut writer, &chunk)?;
                writer.write_all(b"\n")?;
                report.indexed_chunks += 1;
            }
            continue;
        }
        let temp_dir = temp_root.join(format!("{}-{file_number}", std::process::id()));
        if temp_dir.exists() {
            fs::remove_dir_all(&temp_dir)?;
        }
        fs::create_dir_all(&temp_dir)?;

        let mut command = Command::new(&docling);
        command
            .arg("--to")
            .arg("json,chunks")
            .arg("--chunker")
            .arg("hybrid")
            .arg("--chunk-tokenizer")
            .arg(&tokenizer)
            .arg("--chunk-max-tokens")
            .arg("512")
            .arg("--chunk-markdown-tables")
            .arg("--output")
            .arg(&temp_dir);
        if extension == "pdf" {
            // Keep layout and TableFormer enabled so table cells retain row/column
            // structure; OCR remains off for digital PDFs.
            command.arg("--no-ocr");
        }
        let result = command.arg(path).output();
        let stem = path
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or("document");
        let chunk_path = temp_dir.join(format!("{stem}.chunks.json"));
        let document_path = temp_dir.join(format!("{stem}.json"));

        match result {
            Ok(result)
                if result.status.success() && chunk_path.is_file() && document_path.is_file() =>
            {
                let parsed = parse_chunks(&document_path, &chunk_path, path, relative, &extension)?;
                if parsed.is_empty() {
                    report.empty_files += 1;
                }
                for chunk in parsed {
                    serde_json::to_writer(&mut writer, &chunk)?;
                    writer.write_all(b"\n")?;
                    report.indexed_chunks += 1;
                }
            }
            _ => {
                report.failed_files += 1;
                eprintln!("Docling failed: {}", relative.display());
            }
        }
        let _ = fs::remove_dir_all(&temp_dir);
    }

    writer.flush()?;
    let report_path = output.with_extension("report.json");
    serde_json::to_writer_pretty(File::create(&report_path)?, &report)?;
    println!(
        "Ingest complete: {} supported files, {} chunks, {} empty, {} failed, {} images deferred. Output: {}",
        report.supported_files,
        report.indexed_chunks,
        report.empty_files,
        report.failed_files,
        report.skipped_images,
        output.display()
    );
    Ok(())
}

fn collect_files(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, paths)?;
        } else if path.is_file() {
            paths.push(path);
        }
    }
    Ok(())
}

fn parse_chunks(
    document_path: &Path,
    chunks_path: &Path,
    source_path: &Path,
    relative: &Path,
    extension: &str,
) -> Result<Vec<DocumentChunk>> {
    let document: Value = serde_json::from_reader(File::open(document_path)?)
        .with_context(|| format!("reading Docling document for {}", relative.display()))?;
    let chunks: Value = serde_json::from_reader(File::open(chunks_path)?)
        .with_context(|| format!("reading Docling chunks for {}", relative.display()))?;
    let version = document
        .pointer("/origin/binary_hash")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let locations = build_item_locations(&document);
    let docx_header_rows = if extension == "docx" {
        extract_docx_header_rows(source_path)?
    } else {
        Vec::new()
    };
    let items = chunks
        .get("hybrid")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let source = relative.to_string_lossy().replace('\\', "/");
    let title = relative
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("SFS document")
        .to_string();
    let language = infer_language(relative);

    let mut output = Vec::new();
    let mut seen_tables = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let refs = item.get("doc_items").and_then(Value::as_array);
        let table_refs: Vec<&str> = refs
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|reference| {
                locations
                    .get(*reference)
                    .and_then(|table| table.get("label"))
                    .and_then(Value::as_str)
                    == Some("table")
            })
            .collect();
        if !table_refs.is_empty() {
            for table_ref in table_refs {
                if seen_tables.insert(table_ref.to_string()) {
                    if let Some(table) = locations.get(table_ref) {
                        output.extend(build_table_chunks(
                            table,
                            table_ref,
                            &locations,
                            extension,
                            &source,
                            &title,
                            &language,
                            &version,
                            &docx_header_rows,
                        ));
                    }
                }
            }
            continue;
        }

        let Some(text) = item
            .get("contextualize")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .or_else(|| item.get("text").and_then(Value::as_str))
            .map(str::trim)
        else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let location = make_location(refs, &locations, extension, index + 1);
        output.push(DocumentChunk {
            id: format!("{}::chunk-{:06}", source, index + 1),
            text: text.to_string(),
            source: source.clone(),
            title: title.clone(),
            location,
            language: language.clone(),
            document_version: version.clone(),
            table_blocks: Vec::new(),
        });
    }
    Ok(output)
}

fn parse_xlsx(path: &Path, relative: &Path) -> Result<Vec<DocumentChunk>> {
    let mut workbook: Xlsx<_> = open_workbook(path)
        .with_context(|| format!("opening XLSX workbook {}", relative.display()))?;
    let sheet_names = workbook.sheet_names();
    workbook
        .load_tables()
        .context("loading XLSX table metadata")?;

    // Excel structured tables explicitly store header names. Keep those names
    // as header metadata; ordinary worksheets without table metadata remain
    // unlabelled rather than guessing that their first row is a header.
    let mut table_headers: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for sheet_name in &sheet_names {
        let table_names = workbook
            .table_names_in_sheet(sheet_name)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        for table_name in table_names {
            if let Ok(table) = workbook.table_by_name(&table_name) {
                table_headers
                    .entry(table.sheet_name().to_string())
                    .or_default()
                    .push(table.columns().to_vec());
            }
        }
    }

    let source = relative.to_string_lossy().replace('\\', "/");
    let title = relative
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("SFS document")
        .to_string();
    let language = infer_language(relative);
    let version = file_fingerprint(path)?;
    let mut output = Vec::new();

    for (sheet_index, sheet_name) in sheet_names.iter().enumerate() {
        let range = workbook
            .worksheet_range(sheet_name)
            .with_context(|| format!("reading XLSX sheet {sheet_name}"))?;
        if range.is_empty() {
            continue;
        }
        let Some((start_row, start_column)) = range.start() else {
            continue;
        };
        let Some((end_row, end_column)) = range.end() else {
            continue;
        };
        let merged = workbook
            .merge_cells_by_sheet_name(sheet_name)
            .with_context(|| format!("reading merged cells in XLSX sheet {sheet_name}"))?;
        let header_rows = table_headers
            .get(sheet_name)
            .into_iter()
            .flatten()
            .filter_map(|headers| find_header_row(&range, headers))
            .collect::<BTreeSet<_>>();

        let cells = range
            .used_cells()
            .filter_map(|(relative_row, relative_column, value)| {
                if matches!(value, Data::Empty) {
                    return None;
                }
                let absolute_row = start_row as usize + relative_row;
                let absolute_column = start_column as usize + relative_column;
                let merged_range = merged.iter().find(|dimension| {
                    dimension.start.0 as usize == absolute_row
                        && dimension.start.1 as usize == absolute_column
                });
                let row_span = merged_range
                    .map(|dimension| dimension.end.0 as usize - absolute_row + 1)
                    .unwrap_or(1);
                let column_span = merged_range
                    .map(|dimension| dimension.end.1 as usize - absolute_column + 1)
                    .unwrap_or(1);
                Some(TableCell {
                    row: relative_row,
                    column: relative_column,
                    row_span,
                    column_span,
                    text: value.to_string(),
                    row_header: false,
                    column_header: header_rows.contains(&relative_row),
                    source_coordinate: Some(format!(
                        "{}{}",
                        column_name(absolute_column as u64),
                        absolute_row + 1
                    )),
                })
            })
            .collect::<Vec<_>>();
        if cells.is_empty() {
            continue;
        }

        let cell_range = format!(
            "{}{}:{}{}",
            column_name(start_column as u64),
            start_row + 1,
            column_name(end_column as u64),
            end_row + 1
        );
        let location = format!("Sheet '{}'!{}", sheet_name, cell_range);
        let block = TableBlock {
            id: format!("{}::sheet-{}", source, sheet_index + 1),
            caption: sheet_name.clone(),
            location: location.clone(),
            provenance: Some(TableProvenance::Xlsx {
                sheet_name: sheet_name.clone(),
                cell_range: cell_range.clone(),
            }),
            cells,
        };
        output.extend(chunk_table_block(
            block,
            &source,
            &title,
            &language,
            &version,
            location,
        ));
    }
    Ok(output)
}

fn find_header_row(range: &calamine::Range<Data>, headers: &[String]) -> Option<usize> {
    if headers.is_empty() {
        return None;
    }
    range.rows().enumerate().find_map(|(row_index, row)| {
        let matches = row.windows(headers.len()).any(|window| {
            window
                .iter()
                .zip(headers)
                .all(|(value, header)| value.to_string() == *header)
        });
        matches.then_some(row_index)
    })
}

fn file_fingerprint(path: &Path) -> Result<String> {
    let metadata = fs::metadata(path)?;
    Ok(format!(
        "{}:{}",
        metadata.len(),
        metadata
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs()
    ))
}

fn chunk_table_block(
    table: TableBlock,
    source: &str,
    title: &str,
    language: &str,
    version: &str,
    location_prefix: String,
) -> Vec<DocumentChunk> {
    let rows = table
        .cells
        .iter()
        .map(|cell| cell.row)
        .collect::<BTreeSet<_>>();
    if rows.is_empty() {
        return Vec::new();
    }
    let header_end = table
        .cells
        .iter()
        .filter(|cell| cell.column_header)
        .map(|cell| cell.row)
        .max();
    let field_label_row = header_end.and_then(|last_header| {
        table
            .cells
            .iter()
            .filter(|cell| {
                cell.row > last_header
                    && cell.column_span > 1
                    && !cell.column_header
                    && !cell.row_header
            })
            .map(|cell| cell.row)
            .min()
    });
    let prefix_end = field_label_row.or(header_end);
    let prefix_cells = table
        .cells
        .iter()
        .filter(|cell| prefix_end.is_some_and(|last_prefix| cell.row <= last_prefix))
        .cloned()
        .collect::<Vec<_>>();
    let data_rows = rows
        .into_iter()
        .filter(|row| !prefix_end.is_some_and(|last_prefix| *row <= last_prefix))
        .collect::<Vec<_>>();
    let row_groups = if data_rows.is_empty() {
        vec![data_rows]
    } else {
        data_rows.chunks(8).map(<[usize]>::to_vec).collect()
    };
    row_groups
        .into_iter()
        .enumerate()
        .filter_map(|(block_index, rows)| {
            let row_start = rows
                .first()
                .copied()
                .or_else(|| table.cells.iter().map(|cell| cell.row).min())?;
            let row_end = rows
                .last()
                .copied()
                .or_else(|| table.cells.iter().map(|cell| cell.row).max())?;
            let mut cells = prefix_cells.clone();
            cells.extend(
                table
                    .cells
                    .iter()
                    .filter(|cell| rows.contains(&cell.row))
                    .cloned(),
            );
            Some(make_table_chunk(
                &table,
                cells,
                source,
                title,
                language,
                version,
                &location_prefix,
                row_start,
                row_end,
                block_index,
            ))
        })
        .collect()
}

fn make_table_chunk(
    table: &TableBlock,
    cells: Vec<TableCell>,
    source: &str,
    title: &str,
    language: &str,
    version: &str,
    location_prefix: &str,
    row_start: usize,
    row_end: usize,
    block_index: usize,
) -> DocumentChunk {
    let mut search_block = table.clone();
    search_block.id = format!("{}:rows-{}-{}", table.id, row_start + 1, row_end + 1);
    search_block.cells = cells;
    let search_text = search_block.as_context_text();
    DocumentChunk {
        id: format!("{}::table-block-{:03}", table.id, block_index),
        text: search_text,
        source: source.to_string(),
        title: title.to_string(),
        location: format!("{location_prefix}, rows {}-{}", row_start + 1, row_end + 1),
        language: language.to_string(),
        document_version: version.to_string(),
        table_blocks: vec![table.clone()],
    }
}

fn build_table_chunks(
    table: &Value,
    table_ref: &str,
    locations: &serde_json::Map<String, Value>,
    extension: &str,
    source: &str,
    title: &str,
    language: &str,
    version: &str,
    docx_header_rows: &[BTreeSet<usize>],
) -> Vec<DocumentChunk> {
    let Some(raw_cells) = table.pointer("/data/table_cells").and_then(Value::as_array) else {
        return Vec::new();
    };
    let cells: Vec<TableCell> = raw_cells
        .iter()
        .filter_map(|cell| {
            let text = cell.get("text").and_then(Value::as_str)?.trim();
            if text.is_empty() {
                return None;
            }
            let row = cell.get("start_row_offset_idx").and_then(Value::as_u64)? as usize;
            let column = cell.get("start_col_offset_idx").and_then(Value::as_u64)? as usize;
            let end_row = cell
                .get("end_row_offset_idx")
                .and_then(Value::as_u64)
                .unwrap_or(row as u64 + 1) as usize;
            let end_column = cell
                .get("end_col_offset_idx")
                .and_then(Value::as_u64)
                .unwrap_or(column as u64 + 1) as usize;
            let is_column_header = if extension == "docx" {
                let table_index = docling_table_index(table_ref).unwrap_or(0);
                docx_header_rows
                    .get(table_index)
                    .is_some_and(|header_rows| header_rows.contains(&row))
            } else {
                cell.get("column_header")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            };
            Some(TableCell {
                row,
                column,
                row_span: end_row.saturating_sub(row).max(1),
                column_span: end_column.saturating_sub(column).max(1),
                text: text.to_string(),
                row_header: cell
                    .get("row_header")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                column_header: is_column_header,
                source_coordinate: None,
            })
        })
        .collect();
    if cells.is_empty() {
        return Vec::new();
    }

    let caption = table
        .get("captions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|reference| {
            reference
                .as_str()
                .or_else(|| reference.get("$ref").and_then(Value::as_str))
        })
        .filter_map(|reference| locations.get(reference))
        .filter_map(|item| item.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let caption = if caption.trim().is_empty() {
        title.to_string()
    } else {
        caption
    };
    let table_refs = vec![Value::String(table_ref.to_string())];
    let base_location = make_location(Some(&table_refs), locations, extension, 0);
    let last_header_row = cells
        .iter()
        .filter(|cell| cell.column_header)
        .map(|cell| cell.row)
        .max();
    let field_label_row = last_header_row.and_then(|header_row| {
        let mut rows: BTreeMap<usize, Vec<&TableCell>> = BTreeMap::new();
        for cell in &cells {
            rows.entry(cell.row).or_default().push(cell);
        }
        rows.iter()
            .filter(|(row, row_cells)| {
                **row > header_row
                    && row_cells
                        .iter()
                        .any(|cell| !cell.column_header && cell.column_span > 1 && !cell.row_header)
            })
            .map(|(row, _)| *row)
            .min()
    });
    let prefix_end = field_label_row.or(last_header_row);
    let max_row = cells.iter().map(|cell| cell.row).max().unwrap_or(0);
    let first_data_row = if let Some(prefix_end) = prefix_end.filter(|row| max_row > *row) {
        prefix_end + 1
    } else {
        0
    };
    let group_size = 8;
    let mut ranges = Vec::new();
    if first_data_row == 0 {
        ranges.push((0, max_row));
    } else {
        let mut start = first_data_row;
        while start <= max_row {
            ranges.push((start, (start + group_size - 1).min(max_row)));
            start += group_size;
        }
    }

    let table_index = table_ref
        .rsplit('/')
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let full_table = TableBlock {
        id: table_ref.to_string(),
        caption: caption.clone(),
        location: base_location.clone(),
        provenance: Some(docling_provenance(table, table_ref, extension)),
        cells: cells.clone(),
    };
    ranges
        .into_iter()
        .enumerate()
        .filter_map(|(block_index, (row_start, row_end))| {
            let block_cells = cells
                .iter()
                .filter(|cell| {
                    prefix_end.is_some_and(|prefix| cell.row <= prefix)
                        || (cell.row >= row_start && cell.row <= row_end)
                })
                .cloned()
                .collect::<Vec<_>>();
            if block_cells.is_empty() {
                return None;
            }
            let mut search_block = full_table.clone();
            search_block.id = format!("{table_ref}:rows-{}-{}", row_start + 1, row_end + 1);
            search_block.cells = block_cells;
            let search_text = search_block.as_context_text();
            Some(DocumentChunk {
                id: format!("{source}::table-{table_index:03}-block-{block_index:03}"),
                text: search_text,
                source: source.to_string(),
                title: title.to_string(),
                location: format!(
                    "{base_location}, table rows {}-{}",
                    row_start + 1,
                    row_end + 1
                ),
                language: language.to_string(),
                document_version: version.to_string(),
                table_blocks: vec![full_table.clone()],
            })
        })
        .collect()
}

fn extract_docx_header_rows(path: &Path) -> Result<Vec<BTreeSet<usize>>> {
    #[derive(Default)]
    struct TableState {
        row_index: usize,
        row_header: bool,
        in_row: bool,
        in_row_properties: bool,
        header_rows: BTreeSet<usize>,
    }

    let file = File::open(path).with_context(|| format!("opening DOCX {}", path.display()))?;
    let mut archive = ZipArchive::new(file).context("opening DOCX package")?;
    let mut xml = archive
        .by_name("word/document.xml")
        .context("DOCX document.xml is missing")?;
    let mut reader = XmlReader::from_reader(BufReader::new(&mut xml));
    reader.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut tables: Vec<TableState> = Vec::new();
    let mut output = Vec::new();
    loop {
        match reader.read_event_into(&mut buffer)? {
            Event::Start(event) => match event.local_name().as_ref() {
                "tbl" => tables.push(TableState::default()),
                "tr" => {
                    if let Some(table) = tables.last_mut() {
                        table.in_row = true;
                        table.row_header = false;
                    }
                }
                "trPr" => {
                    if let Some(table) = tables.last_mut() {
                        table.in_row_properties = true;
                    }
                }
                "tblHeader" => {
                    if let Some(table) = tables.last_mut().filter(|table| table.in_row_properties) {
                        table.row_header = true;
                    }
                }
                _ => {}
            },
            Event::Empty(event) => {
                if event.local_name().as_ref() == "tblHeader" {
                    if let Some(table) = tables.last_mut().filter(|table| table.in_row_properties) {
                        table.row_header = true;
                    }
                }
            }
            Event::End(event) => match event.local_name().as_ref() {
                "trPr" => {
                    if let Some(table) = tables.last_mut() {
                        table.in_row_properties = false;
                    }
                }
                "tr" => {
                    if let Some(table) = tables.last_mut() {
                        if table.in_row && table.row_header {
                            table.header_rows.insert(table.row_index);
                        }
                        table.row_index += 1;
                        table.in_row = false;
                    }
                }
                "tbl" => {
                    if let Some(table) = tables.pop() {
                        output.push(table.header_rows);
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    Ok(output)
}

fn build_item_locations(document: &Value) -> serde_json::Map<String, Value> {
    let mut map = serde_json::Map::new();
    for key in [
        "texts",
        "tables",
        "pictures",
        "key_value_items",
        "form_items",
    ] {
        if let Some(items) = document.get(key).and_then(Value::as_array) {
            for (index, item) in items.iter().enumerate() {
                let reference = item
                    .get("self_ref")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("#/{key}/{index}"));
                map.insert(reference, item.clone());
            }
        }
    }
    map
}

fn make_location(
    refs: Option<&Vec<Value>>,
    locations: &serde_json::Map<String, Value>,
    extension: &str,
    chunk_number: usize,
) -> String {
    let mut pages = BTreeSet::new();
    let mut row_min: Option<u64> = None;
    let mut row_max: Option<u64> = None;
    let mut col_min: Option<u64> = None;
    let mut col_max: Option<u64> = None;

    if let Some(refs) = refs {
        for reference in refs.iter().filter_map(Value::as_str) {
            let Some(item) = locations.get(reference) else {
                continue;
            };
            if let Some(provenance) = item.get("prov").and_then(Value::as_array) {
                for entry in provenance {
                    if let Some(page) = entry.get("page_no").and_then(Value::as_u64) {
                        pages.insert(page);
                    }
                }
            }
            if let Some(cells) = item.pointer("/data/table_cells").and_then(Value::as_array) {
                for cell in cells {
                    update_min(
                        &mut row_min,
                        cell.get("start_row_offset_idx").and_then(Value::as_u64),
                    );
                    update_max(
                        &mut row_max,
                        cell.get("end_row_offset_idx").and_then(Value::as_u64),
                    );
                    update_min(
                        &mut col_min,
                        cell.get("start_col_offset_idx").and_then(Value::as_u64),
                    );
                    update_max(
                        &mut col_max,
                        cell.get("end_col_offset_idx").and_then(Value::as_u64),
                    );
                }
            }
        }
    }

    let page_label = match extension {
        "pptx" => "Slide",
        "xlsx" => "Sheet",
        _ => "Page",
    };
    let mut parts = Vec::new();
    if !pages.is_empty() {
        let values = pages
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(format!("{page_label} {values}"));
    }
    if extension == "xlsx" {
        if let (Some(r0), Some(r1), Some(c0), Some(c1)) = (row_min, row_max, col_min, col_max) {
            parts.push(format!(
                "cells {}{}:{}{}",
                column_name(c0),
                r0 + 1,
                column_name(c1),
                r1 + 1
            ));
        }
    }
    if extension == "docx" && parts.is_empty() {
        if let Some(table_index) = refs
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find_map(docling_table_index)
        {
            parts.push(format!("Document table {}", table_index + 1));
        }
    }
    if parts.is_empty() {
        parts.push(format!("Document chunk {chunk_number}"));
    }
    parts.join(", ")
}

fn docling_table_index(reference: &str) -> Option<usize> {
    reference.rsplit('/').next()?.parse().ok()
}

fn docling_provenance(table: &Value, table_ref: &str, extension: &str) -> TableProvenance {
    let table_index = docling_table_index(table_ref).unwrap_or(0);
    let provenance = table.get("prov").and_then(Value::as_array);
    let pages = provenance
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            entry
                .get("page_no")
                .and_then(Value::as_u64)
                .map(|page| page as usize)
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let regions = provenance.into_iter().flatten().filter_map(|entry| {
        let bbox = entry.get("bbox")?;
        Some(PageRegion {
            page_number: entry.get("page_no")?.as_u64()? as usize,
            bbox: BoundingBox {
                left: bbox.get("l")?.as_f64()?,
                top: bbox.get("t")?.as_f64()?,
                right: bbox.get("r")?.as_f64()?,
                bottom: bbox.get("b")?.as_f64()?,
            },
        })
    });
    let regions = regions.collect::<Vec<_>>();
    let bbox = regions.first().map(|region| region.bbox.clone());
    match extension {
        "pdf" => TableProvenance::Pdf {
            pages,
            bbox,
            regions,
        },
        "pptx" => TableProvenance::Pptx {
            slide_number: pages.first().copied(),
            table_index,
        },
        _ => TableProvenance::Docx { table_index },
    }
}

fn update_min(slot: &mut Option<u64>, value: Option<u64>) {
    if let Some(value) = value {
        *slot = Some(slot.map_or(value, |old| old.min(value)));
    }
}

fn update_max(slot: &mut Option<u64>, value: Option<u64>) {
    if let Some(value) = value {
        *slot = Some(slot.map_or(value, |old| old.max(value)));
    }
}

fn column_name(mut index: u64) -> String {
    let mut name = String::new();
    loop {
        let rem = (index % 26) as u8;
        name.insert(0, (b'A' + rem) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}

fn infer_language(path: &Path) -> String {
    for component in path.components() {
        let name = component.as_os_str().to_string_lossy();
        let code = name
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(code.as_str(), "de" | "fr" | "it" | "en") {
            return code;
        }
    }
    "auto".to_string()
}
