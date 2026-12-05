use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentChunk {
    pub id: String,
    pub text: String,
    pub source: String,
    pub location: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub document_version: String,
    #[serde(default)]
    pub table_blocks: Vec<TableBlock>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TableBlock {
    pub id: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<TableProvenance>,
    pub cells: Vec<TableCell>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TableProvenance {
    Pdf {
        pages: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bbox: Option<BoundingBox>,
        #[serde(default)]
        regions: Vec<PageRegion>,
    },
    Docx {
        table_index: usize,
    },
    Pptx {
        slide_number: Option<usize>,
        table_index: usize,
    },
    Xlsx {
        sheet_name: String,
        cell_range: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageRegion {
    pub page_number: usize,
    pub bbox: BoundingBox,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundingBox {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TableCell {
    pub row: usize,
    pub column: usize,
    #[serde(default = "one")]
    pub row_span: usize,
    #[serde(default = "one")]
    pub column_span: usize,
    pub text: String,
    #[serde(default)]
    pub row_header: bool,
    #[serde(default)]
    pub column_header: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_coordinate: Option<String>,
}

fn one() -> usize {
    1
}

impl TableBlock {
    /// A search- and LLM-friendly serialization that keeps Docling's row,
    /// column, span, and header information attached to each cell.
    pub fn as_context_text(&self) -> String {
        let mut rows: std::collections::BTreeMap<usize, Vec<&TableCell>> =
            std::collections::BTreeMap::new();
        for cell in self
            .cells
            .iter()
            .filter(|cell| !cell.text.trim().is_empty())
        {
            rows.entry(cell.row).or_default().push(cell);
        }

        let mut output = String::new();
        if !self.location.trim().is_empty() {
            output.push_str(&format!("Table location: {}\n", self.location.trim()));
        }
        if !self.caption.trim().is_empty() {
            output.push_str(&format!("Table: {}\n", self.caption.trim()));
        }
        let header_end = self
            .cells
            .iter()
            .filter(|cell| cell.column_header)
            .map(|cell| cell.row)
            .max();
        let field_label_row = header_end.and_then(|header_end| {
            rows.iter()
                .filter(|(row, cells)| {
                    **row > header_end
                        && cells.iter().any(|cell| {
                            !cell.column_header && cell.column_span > 1 && !cell.row_header
                        })
                })
                .map(|(row, _)| *row)
                .min()
        });
        let mut column_headers: std::collections::BTreeMap<usize, Vec<String>> =
            std::collections::BTreeMap::new();
        for cell in self.cells.iter().filter(|cell| cell.column_header) {
            for column in cell.column..cell.column.saturating_add(cell.column_span) {
                let headers = column_headers.entry(column).or_default();
                if headers.last().is_none_or(|last| last != cell.text.trim()) {
                    headers.push(cell.text.trim().to_string());
                }
            }
        }
        for (row_index, mut cells) in rows {
            cells.sort_by_key(|cell| cell.column);
            let is_header_row = header_end.is_some_and(|end| row_index <= end);
            let row_kind = if header_end.is_some_and(|end| row_index <= end) {
                "Header row"
            } else if field_label_row == Some(row_index) {
                "Field labels"
            } else {
                "Data row"
            };
            let cells = cells
                .into_iter()
                .map(|cell| {
                    let last_column = cell.column + cell.column_span.saturating_sub(1);
                    let column = if last_column == cell.column {
                        format!("column {}", cell.column + 1)
                    } else {
                        format!("columns {}-{}", cell.column + 1, last_column + 1)
                    };
                    let mut flags = Vec::new();
                    if cell.column_header {
                        flags.push("column header");
                    }
                    if cell.row_header {
                        flags.push("row header");
                    }
                    let flag_text = if flags.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", flags.join(", "))
                    };
                    let row_span = if cell.row_span > 1 {
                        format!(
                            "; applies to rows {}-{}",
                            cell.row + 1,
                            cell.row + cell.row_span
                        )
                    } else {
                        String::new()
                    };
                    let coordinate = cell
                        .source_coordinate
                        .as_deref()
                        .map(|value| format!("; source cell {value}"))
                        .unwrap_or_default();
                    format!(
                        "{column}{flag_text}{row_span}{coordinate}: {}",
                        cell.text.trim()
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            if !cells.is_empty() {
                output.push_str(&format!("{row_kind} {}: {cells}\n", row_index + 1));
                if !is_header_row && field_label_row != Some(row_index) {
                    let signed = self
                        .cells
                        .iter()
                        .filter(|cell| cell.row == row_index && !cell.column_header)
                        .map(|cell| {
                            let header = column_headers
                                .get(&cell.column)
                                .filter(|headers| !headers.is_empty())
                                .map(|headers| headers.join(" / "))
                                .unwrap_or_else(|| format!("column {}", cell.column + 1));
                            format!("{header} = {}", cell.text.trim())
                        })
                        .collect::<Vec<_>>();
                    if !signed.is_empty() {
                        output.push_str(&format!(
                            "Signed row {}: {}\n",
                            row_index + 1,
                            signed.join("; ")
                        ));
                    }
                }
            }
        }
        output.trim_end().to_string()
    }
}

impl TableBlock {
    /// Overview of a large table computed over all of its rows: for each
    /// group of the first column, the distinct values of every column with
    /// few distinct values (e.g. "PVC: thickness 1.2, 1.5, 1.6, 1.8").
    /// Lets the model answer "which values exist" questions that a few
    /// retrieved rows cannot.
    pub fn overview(&self) -> String {
        use std::collections::{BTreeMap, BTreeSet};
        let header_end = self
            .cells
            .iter()
            .filter(|c| c.column_header)
            .map(|c| c.row)
            .max();
        let mut names: BTreeMap<usize, String> = BTreeMap::new();
        for cell in self.cells.iter().filter(|c| c.column_header) {
            names
                .entry(cell.column)
                .and_modify(|n| n.push_str(&format!(" / {}", cell.text.trim())))
                .or_insert_with(|| cell.text.trim().to_string());
        }
        let mut rows: BTreeMap<usize, BTreeMap<usize, String>> = BTreeMap::new();
        for cell in &self.cells {
            if header_end.is_some_and(|end| cell.row <= end) || cell.text.trim().is_empty() {
                continue;
            }
            rows.entry(cell.row)
                .or_default()
                .insert(cell.column, cell.text.trim().to_string());
        }
        let Some(&group_column) = rows.values().flat_map(|r| r.keys()).min() else {
            return String::new();
        };
        let mut groups: BTreeMap<String, BTreeMap<usize, BTreeSet<String>>> = BTreeMap::new();
        for row in rows.values() {
            let Some(group) = row.get(&group_column) else {
                continue;
            };
            if group.len() > 40 {
                continue;
            }
            for (column, value) in row {
                if *column != group_column && value.len() <= 40 {
                    groups
                        .entry(group.clone())
                        .or_default()
                        .entry(*column)
                        .or_default()
                        .insert(value.clone());
                }
            }
        }
        if groups.is_empty() || groups.len() > 12 {
            return String::new();
        }
        let mut out = format!(
            "Overview of all {} rows, grouped by first column:",
            rows.len()
        );
        for (group, columns) in &groups {
            let parts: Vec<String> = columns
                .iter()
                .filter(|(_, values)| values.len() >= 2 && values.len() <= 12)
                .map(|(column, values)| {
                    let name = names
                        .get(column)
                        .cloned()
                        .unwrap_or_else(|| format!("column {}", column + 1));
                    format!(
                        "{name}: {}",
                        values.iter().cloned().collect::<Vec<_>>().join(", ")
                    )
                })
                .collect();
            if !parts.is_empty() {
                out.push_str(&format!(
                    "\n- {group} ({} rows): {}",
                    rows.values()
                        .filter(|r| r.get(&group_column) == Some(group))
                        .count(),
                    parts.join("; ")
                ));
            }
        }
        out
    }

    /// Short form for the embedder and for Apertus: header rows as plain cell
    /// text and each data row as "header = value" pairs, without the cell
    /// coordinates and flags of [`TableBlock::as_context_text`].
    pub fn compact_text(&self) -> String {
        compact_table_text(&self.as_context_text())
    }
}

/// Condenses the verbose table serialization (as stored in table chunks) to
/// what carries meaning. Other text passes through unchanged.
pub fn compact_table_text(text: &str) -> String {
    let mut output = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Signed row ") {
            output.push(format!("Row {rest}"));
        } else if line.starts_with("Header row ") || line.starts_with("Field labels ") {
            let label = if line.starts_with("Header") {
                "Header"
            } else {
                "Labels"
            };
            let cells = line
                .split_once(": ")
                .map(|(_, cells)| cell_texts(cells))
                .unwrap_or_default();
            if !cells.is_empty() {
                output.push(format!("{label}: {}", cells.join(" | ")));
            }
        } else if line.starts_with("Data row ") {
            // Its content is repeated, with headers, in the following signed row.
        } else {
            output.push(line.to_string());
        }
    }
    output.join("\n")
}

/// "column 1 [column header]: Product; column 2: L mm" → ["Product", "L mm"].
fn cell_texts(cells: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = cells;
    loop {
        let next = ["; column ", "; columns "]
            .iter()
            .filter_map(|marker| rest.find(marker))
            .min();
        let (part, tail) = match next {
            Some(index) => (&rest[..index], Some(&rest[index + 2..])),
            None => (rest, None),
        };
        let value = part
            .rsplit_once("]: ")
            .map(|(_, value)| value)
            .or_else(|| part.split_once(": ").map(|(_, value)| value))
            .unwrap_or(part)
            .trim();
        if !value.is_empty() {
            parts.push(value.to_string());
        }
        match tail {
            Some(tail) => rest = tail,
            None => return parts,
        }
    }
}

impl DocumentChunk {
    /// Text sent to the embedder: the document title gives short chunks the
    /// product context (e.g. "BS-6.1_Product Sheet_EN") they otherwise lack,
    /// and tables are condensed so cell markup does not drown their content.
    pub fn embedding_text(&self) -> String {
        let text = if self.table_blocks.is_empty() {
            self.retrieval_text()
        } else {
            compact_table_text(&self.retrieval_text())
        };
        if self.title.trim().is_empty() {
            text
        } else {
            format!("Document: {}\n{}", self.title.trim(), text)
        }
    }

    pub fn retrieval_text(&self) -> String {
        if !self.table_blocks.is_empty() {
            // Table chunks carry their searchable signed rows in `text` and
            // retain the complete normalized tables separately as evidence.
            return self.text.clone();
        }
        self.text.clone()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetrievedChunk {
    pub id: String,
    pub text: String,
    pub source: String,
    pub location: String,
    pub language: String,
    pub title: String,
    pub score: f32,
    #[serde(default)]
    pub table_blocks: Vec<TableBlock>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerStatus {
    Answered,
    NeedsClarification,
    NotInDocuments,
    OutOfScope,
    NeedsHumanReview,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Citation {
    pub id: String,
    pub source: String,
    pub title: String,
    pub location: String,
    pub excerpt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AskRequest {
    pub question: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub mode: String,
}

fn default_language() -> String {
    "auto".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AskResponse {
    pub status: AnswerStatus,
    pub answer: String,
    pub citations: Vec<Citation>,
    pub latency_ms: u128,
    pub cached: bool,
    pub verifier_used: bool,
    pub corpus_version: String,
    pub request_id: String,
    #[serde(default)]
    pub model: String,
    /// How this answer was produced: every stage, its service and timing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<PipelineTrace>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PipelineTrace {
    /// "rules", "cache", "knowledge + retrieval" or "retrieval".
    pub path: String,
    pub language: String,
    pub collection: String,
    pub steps: Vec<TraceStep>,
    pub sources: Vec<TraceSource>,
    #[serde(default)]
    pub hashes: Vec<(String, String)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceStep {
    pub id: String,
    pub label: String,
    pub service: String,
    pub detail: String,
    pub ms: f64,
    /// "ok", "skip", "hit" or "flag".
    pub state: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceSource {
    pub id: String,
    /// "knowledge", "document" or "chunk".
    pub kind: String,
    pub title: String,
    pub location: String,
    pub tier: u8,
    pub score: f32,
    pub cited: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelAnswer {
    pub status: String,
    pub answer: String,
    #[serde(default)]
    pub citation_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationResult {
    pub passed: bool,
    #[serde(default)]
    pub issues: Vec<String>,
}
