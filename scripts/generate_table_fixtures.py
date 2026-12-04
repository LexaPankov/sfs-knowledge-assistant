#!/usr/bin/env python3
"""Generate small, content-bearing fixtures for the four table ingestion paths."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import html

OUT = Path(__file__).resolve().parents[1] / "tests" / "fixtures"
OUT.mkdir(parents=True, exist_ok=True)


def package(path, files):
    with ZipFile(path, "w", ZIP_DEFLATED) as z:
        for name, body in files.items():
            z.writestr(name, body)


def docx_fixture():
    def cell(text, span=1):
        span_xml = f'<w:gridSpan w:val="{span}"/>' if span > 1 else ""
        return f'<w:tc><w:tcPr>{span_xml}</w:tcPr><w:p><w:r><w:t>{html.escape(text)}</w:t></w:r></w:p></w:tc>'
    rows = [
        "<w:tr>" + cell("Technical specification", 3) + "</w:tr>",
        '<w:tr><w:trPr><w:tblHeader w:val="true"/></w:trPr>' + "".join(cell(x) for x in ["Product", "Thickness (mm)", "Fire class"]) + "</w:tr>",
        "<w:tr>" + "".join(cell(x) for x in ["Panel A", "12.5", "A2-s1,d0"]) + "</w:tr>",
        "<w:tr>" + "".join(cell(x) for x in ["Panel B", "15", "A1"]) + "</w:tr>",
    ]
    document = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>'
        '<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="2500"/><w:gridCol w:w="2500"/></w:tblGrid>'
        + "".join(rows) + '</w:tbl><w:sectPr/></w:body></w:document>')
    package(OUT / "technical_spec.docx", {
        "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
        "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
        "word/document.xml": document,
    })


def pptx_fixture():
    def text(value):
        return f'<a:p><a:r><a:rPr lang="en-US"/><a:t>{html.escape(value)}</a:t></a:r><a:endParaRPr lang="en-US"/></a:p>'
    rows = [["Product", "Thickness (mm)", "Weight (kg/m²)"], ["Board A", "12.5", "10.2"], ["Board B", "15", "12.4"]]
    row_xml = "".join('<a:tr h="300000">' + "".join(
        f'<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{text(value)}</a:txBody><a:tcPr/></a:tc>'
        for value in row) + '</a:tr>' for row in rows)
    slide = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">'
        '<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>'
        '<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="2" name="Comparison Table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="500000" y="500000"/><a:ext cx="8000000" cy="2500000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr><a:tblGrid><a:gridCol w="3000000"/><a:gridCol w="2500000"/><a:gridCol w="2500000"/></a:tblGrid>'
        + row_xml + '</a:tbl></a:graphicData></a:graphic></p:graphicFrame></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>')
    package(OUT / "product_comparison.pptx", {
        "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/></Types>',
        "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>',
        "ppt/presentation.xml": '<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst><p:sldSz cx="9144000" cy="6858000" type="screen4x3"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>',
        "ppt/_rels/presentation.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/></Relationships>',
        "ppt/slides/slide1.xml": slide,
    })


def xlsx_fixture():
    strings = ["Product", "Thickness (mm)", "Fire class", "Panel A", "A2-s1,d0", "Panel B", "A1", "Comparison", "Option", "Width (mm)", "Board C", "1200", "Board D", "1250"]
    sst = '<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="14" uniqueCount="14">' + "".join(f'<si><t>{html.escape(s)}</t></si>' for s in strings) + '</sst>'
    def si(index): return f'<c t="s"><v>{index}</v></c>'
    def num(value): return f'<c><v>{value}</v></c>'
    sheet1 = ('<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><dimension ref="A1:C3"/><sheetData>'
        '<row r="1">' + ''.join(f'<c r="{c}1" t="s"><v>{i}</v></c>' for c,i in zip(['A','B','C'],[0,1,2])) + '</row>'
        '<row r="2"><c r="A2" t="s"><v>3</v></c><c r="B2"><v>12.5</v></c><c r="C2" t="s"><v>4</v></c></row>'
        '<row r="3"><c r="A3" t="s"><v>5</v></c><c r="B3"><v>15</v></c><c r="C3" t="s"><v>6</v></c></row>'
        '</sheetData><tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>')
    sheet2 = ('<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><dimension ref="A1:C4"/><sheetData>'
        '<row r="1"><c r="A1" t="s"><v>7</v></c></row>'
        '<row r="2"><c r="A2" t="s"><v>8</v></c><c r="B2" t="s"><v>9</v></c><c r="C2" t="s"><v>1</v></c></row>'
        '<row r="3"><c r="A3" t="s"><v>10</v></c><c r="B3"><v>1200</v></c><c r="C3"><v>12.5</v></c></row>'
        '<row r="4"><c r="A4" t="s"><v>12</v></c><c r="B4"><v>1250</v></c><c r="C4"><v>15</v></c></row>'
        '</sheetData><mergeCells count="1"><mergeCell ref="A1:C1"/></mergeCells><tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>')
    table = lambda ref, name, headers: ('<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="1" name="' + name + '" displayName="' + name + '" ref="' + ref + '" totalsRowShown="0"><autoFilter ref="' + ref + '"/><tableColumns count="3">' + ''.join(f'<tableColumn id="{i}" name="{html.escape(h)}"/>' for i,h in enumerate(headers,1)) + '</tableColumns><tableStyleInfo name="TableStyleMedium2" showRowStripes="1"/></table>')
    package(OUT / "multi_sheet_specs.xlsx", {
        "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/tables/table1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/><Override PartName="/xl/tables/table2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/></Types>',
        "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
        "xl/workbook.xml": '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Specs" sheetId="1" r:id="rId1"/><sheet name="Merged Header" sheetId="2" r:id="rId2"/></sheets></workbook>',
        "xl/_rels/workbook.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/></Relationships>',
        "xl/sharedStrings.xml": sst,
        "xl/worksheets/sheet1.xml": sheet1,
        "xl/worksheets/sheet2.xml": sheet2,
        "xl/worksheets/_rels/sheet1.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table1.xml"/></Relationships>',
        "xl/worksheets/_rels/sheet2.xml.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table2.xml"/></Relationships>',
        "xl/tables/table1.xml": table("A1:C3", "SpecTable", ["Product", "Thickness (mm)", "Fire class"]),
        "xl/tables/table2.xml": table("A2:C4", "ComparisonTable", ["Option", "Width (mm)", "Thickness (mm)"]),
    })


def pdf_fixture():
    # A vector-drawn ruled table keeps the fixture digital and reproducible.
    content = ["0.5 w"]
    xs, ys = [40, 235, 390, 570], [700, 660, 620, 580]
    for x in xs:
        content.append(f"{x} {ys[-1]} m {x} {ys[0]} l S")
    for y in ys:
        content.append(f"{xs[0]} {y} m {xs[-1]} {y} l S")
    rows = [["Product", "Thickness (mm)", "Fire class"], ["Panel A", "12.5", "A2-s1,d0"], ["Panel B", "15", "A1"]]
    for ri, row in enumerate(rows):
        y = ys[ri] - 25
        for ci, value in enumerate(row):
            escaped = value.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
            content.append(f"BT /F1 11 Tf 1 0 0 1 {xs[ci]+8} {y} Tm ({escaped}) Tj ET")
    stream = "\n".join(content).encode("ascii")
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream",
    ]
    pdf = bytearray(b"%PDF-1.4\n")
    offsets = [0]
    for i, obj in enumerate(objects, 1):
        offsets.append(len(pdf))
        pdf.extend(f"{i} 0 obj\n".encode() + obj + b"\nendobj\n")
    xref = len(pdf)
    pdf.extend(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    for offset in offsets[1:]:
        pdf.extend(f"{offset:010d} 00000 n \n".encode())
    pdf.extend(f"trailer << /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    (OUT / "technical_spec.pdf").write_bytes(pdf)


if __name__ == "__main__":
    docx_fixture()
    pptx_fixture()
    xlsx_fixture()
    pdf_fixture()
    print(f"Generated four table fixtures in {OUT}")
