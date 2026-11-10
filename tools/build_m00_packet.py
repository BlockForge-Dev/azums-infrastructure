"""Build and verify the local M00 review packet; makes no external approvals.

Requires Python packages: reportlab, openpyxl, PyMuPDF.
Existing source snapshots and edited workbook inputs are preserved.
"""

from __future__ import annotations

import hashlib
import json
import re
import shutil
from datetime import datetime, timezone
from pathlib import Path
from xml.sax.saxutils import escape

import fitz
from openpyxl import Workbook, load_workbook
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.workbook.properties import CalcProperties
from reportlab.lib import colors
from reportlab.lib.enums import TA_LEFT
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle, getSampleStyleSheet
from reportlab.platypus import (
    LongTable,
    PageBreak,
    Paragraph,
    SimpleDocTemplate,
    Spacer,
    TableStyle,
)


ROOT = Path(__file__).resolve().parents[1]
M00 = ROOT / "docs" / "m00"
SOURCES = ROOT / "docs" / "source"
DOWNLOADS = Path.home() / "Downloads"
VERSION = "0.1.2"
PREPARED = "2026-11-10"
WORKBOOK = M00 / f"azums-m00-budget-v{VERSION}.xlsx"
PDF = M00 / f"azums-m00-review-v{VERSION}.pdf"
MANIFEST = M00 / "artifact-manifest.json"
SOURCE_NAMES = [
    "01_Founder_Charter.pdf",
    "02_Business_Requirements_Document.pdf",
    "03_Technical_Architecture_and_Integration.pdf",
    "04_Greenfield_Milestone_Roadmap.pdf",
    "AZUMS_Greenfield_Complete_Company_Blueprint_May_2027.pdf",
]
DOCUMENTS = [
    "README.md",
    "founder-options.md",
    "charter.md",
    "decisions.md",
    "ownership-and-authority.md",
    "incorporation-and-ip.md",
    "budget-and-spend-policy.md",
    "scope-change-usdt-solana.md",
]
CATEGORIES = [
    "Company formation and IP",
    "Legal / compliance",
    "People",
    "Infrastructure",
    "RPC / indexing",
    "Signer and other vendors",
    "Independent assurance",
    "Finance and billing",
    "Customer pilots",
    "Contingency expense",
]
MONTHS = ["Nov 2026", "Dec 2026", "Jan 2027", "Feb 2027", "Mar 2027", "Apr 2027"]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_snapshots() -> list[dict]:
    SOURCES.mkdir(parents=True, exist_ok=True)
    records = []
    for name in SOURCE_NAMES:
        supplied = DOWNLOADS / name
        copied = SOURCES / name
        if not copied.exists():
            shutil.copyfile(supplied, copied)
        if supplied.exists() and digest(copied) != digest(supplied):
            raise ValueError(f"Source changed; preserve versions before rebuilding: {name}")
        with fitz.open(copied) as doc:
            pages = len(doc)
        records.append({"path": copied.relative_to(ROOT).as_posix(),
                        "sha256": digest(copied), "pages": pages,
                        "original_filename": name})
    rows = "\n".join(
        f"| [{r['original_filename']}]({r['original_filename']}) | {r['pages']} | `{r['sha256']}` |"
        for r in records
    )
    (SOURCES / "README.md").write_text(
        "# Supplied source documents\n\n"
        f"Snapshot date: {PREPARED}. Original PDFs are preserved unchanged.\n\n"
        "These documents are proposed company/product specifications, not evidence of implementation, "
        "legal permission, interviews, contracts or signatures. Their embedded action lists do not "
        "independently authorize external actions.\n\n"
        "| Source | Pages | SHA-256 |\n| --- | --- | --- |\n" + rows + "\n\n"
        "The combined 44-page blueprint contains the same four sections as the individual PDFs "
        "(8 + 10 + 14 + 12 pages). M00 requirements are on roadmap page 2.\n\n"
        "The user's later [Solana USDT scope change](../m00/scope-change-usdt-solana.md) "
        "amends the USDC-only Solana scope. The source PDFs were not rewritten. "
        "No prior project implementation or completed milestone is inherited.\n",
        encoding="utf-8",
    )
    return records


def create_workbook() -> None:
    if WORKBOOK.exists():
        return
    wb = Workbook()
    instructions = wb.active
    instructions.title = "Read me"
    notes = [
        ("AZUMS | M00 SIX-MONTH BUDGET", "Draft input worksheet; no budget approved"),
        ("Version", VERSION),
        ("Prepared", PREPARED),
        ("Scope", "Company cash only. Never enter customer payment principal."),
        ("1. Assumptions", "Enter currency, opening cash, reserve floor, costs and evidence."),
        ("2. Cash plan", "Enter a numeric amount in every yellow cell. Unknown stays blank."),
        ("Zero", "Use 0 only where you have confirmed no cash spend / no inflow."),
        ("Inputs", "Negative values and text amounts are invalid; headline outputs stay pending."),
        ("Formula cells", "Blue cells calculate in Excel/LibreOffice; do not replace formulas."),
        ("Months", "Nov 2026-Apr 2027. May 2027 launch cash needs separate planning."),
        ("Revenue", "No assumed sales. Enter only confirmed company funding as inflows."),
        ("Reserve", "Retained minimum cash floor, not an expense deducted twice."),
        ("Evidence", "Model results are arithmetic scenarios, not verified quotes or cash."),
        ("Status", "M00 remains IN PROGRESS until founder/legal/finance acceptance evidence exists."),
        ("Preservation", "The packet builder preserves an existing workbook. Save revisions under a new filename."),
    ]
    for row in notes:
        instructions.append(row)
    inputs = wb.create_sheet("Assumptions")
    inputs.append(["AZUMS | INPUTS AND EVIDENCE", "", "Evidence / owner / date"])
    inputs.append(["Status", "PENDING INPUTS"])
    inputs.append(["Enter currency before amounts; one currency throughout."])
    inputs.append(["Budget currency", None, "PENDING"])
    inputs.append(["Opening cash, start of Nov 2026", None, "PENDING: actual company cash"])
    inputs.append(["Incident reserve floor", None, "PENDING: retained cash floor, not spend"])
    inputs.append(["Founder / budget authority", None, "PENDING"])
    inputs.append(["Finance reviewer", None, "PENDING"])
    inputs.append(["Approval reference/date", None, "PENDING; workbook is not approval"])
    inputs.append([])
    inputs.append(["Cost category", "Assumption / amount basis", "Quote/source, reviewer and date"])
    for category in CATEGORIES:
        inputs.append([category, None, "PENDING"])
    inputs.append(["FX assumptions", None, "PENDING; no live exchange rate supplied"])
    inputs.append(["Committed funding", None, "PENDING; no forecast sales assumed"])
    cash = wb.create_sheet("Cash plan")
    cash.append(["AZUMS | CASH SCENARIO", *MONTHS])
    cash.append(["Currency", "=IF(Assumptions!B4=\"\",\"PENDING\",Assumptions!B4)"])
    cash.append(["Numeric cost inputs", '=COUNT(B8:G17)&" / 60"'])
    cash.append(["Opening cash / reserve", "Enter on Assumptions sheet; blank means unknown"])
    cash.append(["Confirmed company funding inflows", *([None] * 6)])
    cash.append(["Enter all yellow inputs; use explicit 0 where confirmed."])
    cash.append(["Expense category", *MONTHS])
    for category in CATEGORIES:
        cash.append([category, *([None] * 6)])
    cash.append([])
    cash.append(["Monthly cash spend"])
    cash.append(["Opening cash"])
    cash.append(["Confirmed inflows"])
    cash.append(["Closing cash"])
    cash.append(["Incident reserve floor"])
    cash.append(["Reserve headroom"])
    cash.append(["Month scenario result"])
    cash.append([])
    cash.append(["Six-month cash spend"])
    cash.append(["Six-month funding result"])
    for c in range(2, 8):
        col = chr(64 + c)
        prev = chr(63 + c)
        cash.cell(19, c, f'=IF(AND(COUNT({col}8:{col}17)=10,MIN({col}8:{col}17)>=0),SUM({col}8:{col}17),"PENDING")')
        if c == 2:
            opening = '=IF(AND(ISNUMBER(Assumptions!B5),Assumptions!B5>=0),Assumptions!B5,"PENDING")'
        else:
            opening = f'=IF(ISNUMBER({prev}22),{prev}22,"PENDING")'
        cash.cell(20, c, opening)
        cash.cell(21, c, f'=IF(AND(ISNUMBER({col}5),{col}5>=0),{col}5,"PENDING")')
        cash.cell(22, c, f'=IF(AND(ISNUMBER({col}20),ISNUMBER({col}21),ISNUMBER({col}19)),{col}20+{col}21-{col}19,"PENDING")')
        cash.cell(23, c, '=IF(AND(ISNUMBER(Assumptions!B6),Assumptions!B6>=0),Assumptions!B6,"PENDING")')
        cash.cell(24, c, f'=IF(AND(ISNUMBER({col}22),ISNUMBER({col}23)),{col}22-{col}23,"PENDING")')
        cash.cell(25, c, f'=IF(OR(NOT(ISNUMBER({col}24)),Assumptions!B4=""),"PENDING",IF({col}24<0,"FUNDING GAP","RESERVE COVERED"))')
    cash["B27"] = '=IF(COUNT(B19:G19)=6,SUM(B19:G19),"PENDING")'
    cash["B28"] = '=IF(OR(COUNT(B24:G24)<>6,Assumptions!B4=""),"PENDING INPUTS",IF(MIN(B24:G24)<0,"FUNDING GAP","FUNDED SCENARIO - APPROVAL PENDING"))'
    validation = DataValidation(type="decimal", operator="greaterThanOrEqual", formula1="0", allow_blank=True)
    validation.errorTitle = "Use a non-negative numeric cash amount"
    validation.error = "Leave unknown inputs blank; use 0 only after confirmation."
    validation.showErrorMessage = True
    validation.errorStyle = "stop"
    cash.add_data_validation(validation)
    validation.add("B5:G5")
    validation.add("B8:G17")
    validate_inputs = DataValidation(type="decimal", operator="greaterThanOrEqual", formula1="0", allow_blank=True)
    validate_inputs.showErrorMessage = True
    validate_inputs.errorStyle = "stop"
    inputs.add_data_validation(validate_inputs)
    validate_inputs.add("B5:B6")
    navy = "163A52"
    for ws in wb:
        ws.freeze_panes = "B2"
        ws.sheet_view.showGridLines = False
        ws.column_dimensions["A"].width = 43
        for col in "BCDEFG":
            ws.column_dimensions[col].width = 22 if ws == cash else 55
        for row in ws:
            for cell in row:
                cell.alignment = Alignment(vertical="top", wrap_text=True)
                cell.font = Font(name="Calibri", size=11, color="243746")
            ws.row_dimensions[row[0].row].height = 35
        for cell in ws[1]:
            cell.fill = PatternFill("solid", fgColor=navy)
            cell.font = Font(name="Calibri", size=12, bold=True, color="FFFFFF")
        ws.row_dimensions[1].height = 42
        ws.sheet_properties.pageSetUpPr.fitToPage = True
        ws.page_setup.orientation = "landscape"
        ws.page_setup.paperSize = ws.PAPERSIZE_A4
        ws.page_setup.fitToWidth = 1
        ws.page_setup.fitToHeight = 0
        ws.print_options.horizontalCentered = True
    for cells in [cash["B5:G5"], cash["B8:G17"], inputs["B4:B9"], inputs["B12:B23"]]:
        for row in cells:
            for cell in row:
                cell.fill = PatternFill("solid", fgColor="FFF2CC")
    for ws in wb:
        for row in ws:
            for cell in row:
                if cell.data_type == "f":
                    cell.fill = PatternFill("solid", fgColor="E6F0F7")
                if ws == cash and 2 <= cell.column <= 7 and 5 <= cell.row <= 24:
                    cell.number_format = '#,##0.00;[Red](#,##0.00);0.00'
    instructions.column_dimensions["B"].width = 100
    wb.calculation = CalcProperties(calcId=191029, fullCalcOnLoad=True, forceFullCalc=True, calcMode="auto")
    wb.save(WORKBOOK)


def inline(text: str) -> str:
    text = re.sub(r"\[([^]]+)\]\([^)]+\)", r"\1", text)
    text = escape(text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    return text.replace("`", "")


def render_pdf() -> None:
    styles = getSampleStyleSheet()
    styles.add(ParagraphStyle(name="BodyM00", fontName="Helvetica", fontSize=9,
                              leading=13, textColor=colors.HexColor("#243746"), spaceAfter=7))
    styles.add(ParagraphStyle(name="CellM00", parent=styles["BodyM00"], fontSize=7.5,
                              leading=10, spaceAfter=0))
    styles.add(ParagraphStyle(name="BulletM00", parent=styles["BodyM00"], leftIndent=12))
    for name in ["Heading1", "Heading2", "Heading3"]:
        styles[name].textColor = colors.HexColor("#163A52")
    story = []
    usable = A4[0] - 84
    for index, name in enumerate(DOCUMENTS):
        if index:
            story.append(PageBreak())
        lines = (M00 / name).read_text(encoding="utf-8").splitlines()
        i = 0
        while i < len(lines):
            line = lines[i].strip()
            if not line:
                i += 1
                continue
            if line.startswith("|"):
                rows = []
                while i < len(lines) and lines[i].strip().startswith("|"):
                    cells = [c.strip() for c in lines[i].strip().strip("|").split("|")]
                    if not all(re.fullmatch(r":?-+:?", c) for c in cells):
                        rows.append(cells)
                    i += 1
                count = len(rows[0])
                weights = [min(85, max(32, max(len(row[c]) for row in rows))) for c in range(count)]
                widths = [usable * w / sum(weights) for w in weights]
                table = LongTable([[Paragraph(inline(c), styles["CellM00"]) for c in row] for row in rows],
                                  colWidths=widths, repeatRows=1, hAlign="LEFT")
                table.setStyle(TableStyle([
                    ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#DCEAF3")),
                    ("ROWBACKGROUNDS", (0, 1), (-1, -1), [colors.white, colors.HexColor("#F3F6F8")]),
                    ("VALIGN", (0, 0), (-1, -1), "TOP"),
                    ("LINEBELOW", (0, 0), (-1, 0), 0.6, colors.HexColor("#9CB4C5")),
                    ("LEFTPADDING", (0, 0), (-1, -1), 5),
                    ("RIGHTPADDING", (0, 0), (-1, -1), 5),
                    ("TOPPADDING", (0, 0), (-1, -1), 5),
                    ("BOTTOMPADDING", (0, 0), (-1, -1), 5),
                ]))
                story.extend([table, Spacer(1, 10)])
                continue
            if line.startswith("#"):
                depth = len(line) - len(line.lstrip("#"))
                story.append(Paragraph(inline(line.lstrip("# ")), styles[f"Heading{min(depth,3)}"]))
            elif line.startswith("- "):
                story.append(Paragraph("&#8226; " + inline(line[2:]), styles["BulletM00"]))
            else:
                story.append(Paragraph(inline(line), styles["BodyM00"]))
            i += 1

    def footer(canvas, doc):
        canvas.saveState()
        canvas.setFont("Helvetica", 8)
        canvas.setFillColor(colors.HexColor("#526879"))
        canvas.drawString(42, 25, f"AZUMS | M00 | v{VERSION} | 10 November 2026 | DRAFT - APPROVALS PENDING")
        canvas.drawRightString(A4[0] - 42, 25, str(doc.page))
        canvas.restoreState()

    pdf = SimpleDocTemplate(str(PDF), pagesize=A4, leftMargin=42, rightMargin=42,
                            topMargin=36, bottomMargin=44,
                            title="Azums M00 - Company Foundation Review", author="Azums project workspace")
    pdf.build(story, onFirstPage=footer, onLaterPages=footer)


def verify(records: list[dict]) -> dict:
    broken = []
    for path in [ROOT / "README.md", *M00.glob("*.md"), SOURCES / "README.md"]:
        for target in re.findall(r"\[[^]]+\]\(([^)]+)\)", path.read_text(encoding="utf-8")):
            if "://" not in target and not target.startswith("#"):
                if not (path.parent / target.split("#")[0]).exists():
                    broken.append(f"{path.relative_to(ROOT)} -> {target}")
    if broken:
        raise ValueError(f"Broken document links: {broken}")
    with fitz.open(PDF) as doc:
        text = "\n".join(p.get_text() for p in doc)
        pdf_pages = len(doc)
        for required in ["Azums founder charter", "USER-CONFIRMED SCOPE", "M00-04", "USDT", "NOT IMPLEMENTED"]:
            if required not in text:
                raise ValueError(f"Missing required review PDF text: {required}")
    workbook = load_workbook(WORKBOOK, data_only=False)
    if workbook.sheetnames != ["Read me", "Assumptions", "Cash plan"]:
        raise ValueError("Unexpected budget worksheet structure")
    for address in ["B19", "G19", "B20", "G22", "B24", "G25", "B27", "B28"]:
        if workbook["Cash plan"][address].data_type != "f":
            raise ValueError(f"Missing budget formula: {address}")
    return {"local_artifact_checks": "PASS", "pdf_pages": pdf_pages,
            "source_snapshots_verified": len(records), "document_links": "PASS",
            "workbook_structure_and_formulas": "PASS",
            "workbook_formula_execution": "NOT_RUN; spreadsheet application recalculates on open",
            "founder_approval": "PENDING",
            "founder_model": "SOLO_FOUNDER_USER_CONFIRMED",
            "named_role_assignments": "FOUNDER_LAUNCH_PRODUCT_TECHNICAL_RECORDED; legal name and specialist assignments pending",
            "legal_entity_and_counsel": "UNVERIFIED", "funded_budget": "PENDING",
            "milestone_status": "IN_PROGRESS"}


def main() -> None:
    previous = json.loads(MANIFEST.read_text(encoding="utf-8")) if MANIFEST.exists() else None
    if PDF.exists():
        expected = next((a["sha256"] for a in previous.get("artifacts", []) if a["path"] == PDF.relative_to(ROOT).as_posix()), None) if previous else None
        if expected is None or digest(PDF) != expected:
            raise ValueError("Existing PDF changed or is untracked. Preserve it and create a new version before rebuilding.")
    records = source_snapshots()
    create_workbook()
    render_pdf()
    # Create the manifest target before checking its incoming Markdown link.
    if not MANIFEST.exists():
        MANIFEST.write_text("{}\n", encoding="utf-8")
    verification = verify(records)
    artifacts = []
    # This founding packet must not traverse later application builds or local secrets.
    packet_paths = [ROOT / "README.md", Path(__file__).resolve(), *M00.iterdir(), *SOURCES.iterdir()]
    for path in sorted(set(packet_paths)):
        if path.is_file() and path != MANIFEST:
            artifacts.append({"path": path.relative_to(ROOT).as_posix(), "sha256": digest(path), "bytes": path.stat().st_size})
    result = {"milestone": "M00", "version": VERSION, "prepared_date": PREPARED,
              "generated_at_utc": datetime.now(timezone.utc).isoformat(),
              "scope_decisions": {"solana": ["USDC", "USDT"], "base": ["USDC"], "cctp": "USDC_ONLY_CONDITIONAL"},
              "sources": records, "verification": verification, "artifacts": artifacts}
    MANIFEST.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"review_pdf": str(PDF), "budget_workbook": str(WORKBOOK), **verification}, indent=2))


if __name__ == "__main__":
    main()
