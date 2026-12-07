## ADDED Requirements

### Requirement: Phase-1 whole-file units
In phase 1 the indexer SHALL index each selected text file as a single unit with `start_line = 1` and `end_line` = its line count.

#### Scenario: Small file
- **WHEN** a 120-line Go file is indexed in phase 1
- **THEN** exactly one unit exists for it covering lines 1–120

### Requirement: AST chunking for code
From phase 2, files in a language supported by `tree-sitter-language-pack` SHALL be chunked by syntax: a function, method or class of ≤150 lines is one chunk; larger nodes are split recursively by children; adjacent smaller sibling nodes (including imports and comments) are merged until adding the next would exceed 150 lines. Each chunk MUST record start/end lines and, when the node defines one, its symbol name.

#### Scenario: Large class
- **WHEN** a Java class spans 400 lines with ten methods of ~35 lines
- **THEN** the class is emitted as several chunks, none longer than 150 lines, each method wholly inside one chunk, and no line of the class lost

#### Scenario: Chunk symbol
- **WHEN** a Python function `def calc_refund(order):` is chunked
- **THEN** its chunk has `symbol = "calc_refund"` and line range equal to the function's lines

### Requirement: Fallback chunking
Files with no supported grammar, or whose parse tree has error nodes covering more than 30 % of lines, SHALL be chunked into 60-line windows overlapping by 10 lines.

#### Scenario: Unknown extension
- **WHEN** a `.tf` file is indexed and no grammar maps to it
- **THEN** it is split into windows 1–60, 51–110, …

### Requirement: Markdown chunking
Markdown files SHALL be split at H1–H3 headings; each chunk records its heading path (e.g. `Payments > Refunds`). Sections longer than 150 lines MUST be split at blank-line paragraph boundaries.

#### Scenario: Heading path
- **WHEN** a README has `# Payments` then `## Refunds` with 20 lines of text
- **THEN** one chunk covers the Refunds section with heading path `Payments > Refunds`

### Requirement: OpenAPI chunking
YAML or JSON files with a top-level `openapi` or `swagger` key SHALL produce one chunk per path+method containing method, path, summary, description, parameter names and referenced schema names, with the source line range of that operation and `kind = "api"`.

#### Scenario: Endpoint chunk
- **WHEN** `openapi.yaml` defines `post /refunds` with summary "Create refund"
- **THEN** a chunk with `kind = "api"`, symbol `POST /refunds`, and text containing "Create refund" exists

#### Scenario: Invalid YAML
- **WHEN** an `openapi.yaml` fails to parse
- **THEN** it falls back to 60-line window chunking and a warning naming the file is logged
