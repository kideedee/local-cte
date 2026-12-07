## ADDED Requirements

### Requirement: DOCX ingestion
From phase 6, `.docx` files SHALL be read with python-docx and split at Heading-styled paragraphs; each chunk has `kind = "doc"`, a heading path and a locator `§<heading>`; line numbers are paragraph indices.

#### Scenario: Business rule doc
- **WHEN** `QuyTrinhHoanTien.docx` has heading "3.2 Điều kiện hoàn tiền"
- **THEN** a chunk with locator `§3.2 Điều kiện hoàn tiền` and that section's text is indexed

### Requirement: PDF ingestion
`.pdf` files SHALL be read with pypdf per page, split at detected headings (numbered like `3.2` or all-caps lines ≤80 chars), falling back to one chunk per page; locator is `page N`.

#### Scenario: Scanned PDF
- **WHEN** a PDF yields no extractable text on any page
- **THEN** it is not indexed and appears in `index_status.unparsed_files` with reason "no text layer"

#### Scenario: Encrypted or corrupt file
- **WHEN** pypdf or python-docx raises an exception for a file
- **THEN** that file is skipped, listed in `unparsed_files` with the exception message, and indexing continues

### Requirement: Binary-doc size limit
docx and pdf files SHALL be exempt from the 1 MiB text limit but MUST be skipped above 50 MiB.

#### Scenario: Large PDF
- **WHEN** a 120 MiB PDF is present
- **THEN** it is skipped and listed in `unparsed_files` with reason "too large"
