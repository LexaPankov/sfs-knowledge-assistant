use sfs_product_assistant::models::{
    BoundingBox, PageRegion, TableBlock, TableCell, TableProvenance,
};

#[test]
fn table_serialization_preserves_spans_provenance_and_header_mapping() {
    let table = TableBlock {
        id: "fixture::table-1".into(),
        caption: "Technical specification".into(),
        location: "Page 2".into(),
        provenance: Some(TableProvenance::Pdf {
            pages: vec![2],
            bbox: Some(BoundingBox {
                left: 10.0,
                top: 20.0,
                right: 90.0,
                bottom: 70.0,
            }),
            regions: vec![PageRegion {
                page_number: 2,
                bbox: BoundingBox {
                    left: 10.0,
                    top: 20.0,
                    right: 90.0,
                    bottom: 70.0,
                },
            }],
        }),
        cells: vec![
            cell(0, 0, 1, 2, "Product and dimensions", true),
            cell(1, 0, 1, 1, "Product", true),
            cell(1, 1, 1, 1, "Thickness (mm)", true),
            cell(2, 0, 2, 1, "Panel A", false),
            cell(2, 1, 1, 1, "12.5", false),
        ],
    };

    let json = serde_json::to_string(&table).expect("serialize TableBlock");
    let decoded: TableBlock = serde_json::from_str(&json).expect("deserialize TableBlock");
    assert_eq!(decoded.cells[0].column_span, 2);
    assert_eq!(decoded.cells[3].row_span, 2);
    assert!(matches!(
        decoded.provenance,
        Some(TableProvenance::Pdf { .. })
    ));

    let text = decoded.as_context_text();
    assert!(text.contains("Thickness (mm) = 12.5"));
    assert!(text.contains("applies to rows 3-4"));
    assert!(text.contains("columns 1-2"));
}

fn cell(
    row: usize,
    column: usize,
    row_span: usize,
    column_span: usize,
    text: &str,
    column_header: bool,
) -> TableCell {
    TableCell {
        row,
        column,
        row_span,
        column_span,
        text: text.into(),
        row_header: false,
        column_header,
        source_coordinate: None,
    }
}

#[test]
fn compact_text_keeps_headers_and_signed_rows_only() {
    let verbose = "Table location: Page 5\nTable: BS-6.1_Product Sheet\nHeader row 1: column 1 [column header]: Operating process; column 2 [column header]: Recommendation\nData row 2: column 1: Fixing; column 2: Timber: 300-700 rpm\nSigned row 2: Operating process = Fixing; Recommendation = Timber: 300-700 rpm";
    assert_eq!(
        sfs_product_assistant::models::compact_table_text(verbose),
        "Table location: Page 5\nTable: BS-6.1_Product Sheet\nHeader: Operating process | Recommendation\nRow 2: Operating process = Fixing; Recommendation = Timber: 300-700 rpm"
    );
}

#[test]
fn overview_lists_all_values_per_group() {
    use sfs_product_assistant::models::{TableBlock, TableCell};
    let mut cells = Vec::new();
    let rows = [
        ["Type", "Membrane", "Thickness"],
        ["PVC", "A 1,5", "1.5"],
        ["PVC", "B 1,8", "1.8"],
        ["PVC", "C 1,2", "1.2"],
        ["TPO", "D 1,5", "1.5"],
        ["TPO", "E 2,0", "2.0"],
    ];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            cells.push(TableCell {
                row: r,
                column: c,
                row_span: 1,
                column_span: 1,
                text: text.to_string(),
                row_header: false,
                column_header: r == 0,
                source_coordinate: None,
            });
        }
    }
    let table = TableBlock {
        id: "t".into(),
        caption: String::new(),
        location: String::new(),
        provenance: None,
        cells,
    };
    let overview = table.overview();
    assert!(
        overview.contains("- PVC (3 rows):") && overview.contains("Thickness: 1.2, 1.5, 1.8"),
        "{overview}"
    );
    assert!(
        overview.contains("- TPO (2 rows):") && overview.contains("Thickness: 1.5, 2.0"),
        "{overview}"
    );
}
