# Lexer Internals

The lexer scans preprocessed C++ source text into a linear stream of strongly typed tokens, implemented in `src/lexer/`.

---

## 1. Role in the Pipeline

1. **Tokenization**: Classifies source text into keywords, identifiers, numeric literals (decimal, hexadecimal, binary `0b`, octal, floating-point with optional single-quote digit separators), string literals, character literals, and punctuation/operators.
2. **Escape Decoding**: Decodes escape sequences in string and character literals through the shared cursor reader `read_escape` in `src/lexer/mod.rs`, which `src/lexer/literals.rs` and the `#if` expression parser both call: simple escapes (`\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, `\?`, `\\`, `\'`, `\"`, and the GNU `\e`), octal escapes of one to three digits, greedy hexadecimal `\x` escapes, and `\uXXXX`/`\UXXXXXXXX`, with a following UTF-16 surrogate pair combined into one code point (char16_t literals split astral code points back into surrogate pairs at emission time). Octal and hex values are range-checked against the literal element type (255 for narrow, `0xFFFF` for char16_t, unbounded for wide and char32_t); `\x` with no digits and out-of-range values are errors. An unrecognized escape keeps the escaped character itself.
3. **Span Attachment**: Measures the exact line, column, and character length of every token, producing a `Span` used throughout the parser and semantic analyzer for accurate error reporting.

---

## 2. Key Data Structures

Alternative operator spellings such as `and`, `not_eq` and `xor` produce
the same token kinds as their symbolic forms. Integer tokens retain the
unsigned magnitude and raw spelling. The parser uses the base and suffix
to select the C++ type and stores the value as an `i128` in the AST.

- `Lexer`: Scans the input text slice maintaining current byte offset, line number, and column.
- `Token`: The fundamental token unit emitted by the lexer:
  ```rust
  pub struct Token {
      pub kind: TokenKind,
      pub line: usize,
      pub col: usize,
      pub span: Span,
  }
  ```
- `TokenKind`: Enumeration of all accepted lexical symbols:
  - **Literals**: `IntLiteral(u64, String)`, `FloatLiteral(f64, String)`, `CharLiteral(char)`, `StringLiteral(String)`, `BoolLiteral(bool)`, plus the wide-literal kinds `WideStringLiteral(String)`, `U16StringLiteral(String)`, `U32StringLiteral(String)`, `WideCharLiteral(char)`, `U16CharLiteral(char)`, `U32CharLiteral(char)` for the `L`, `u`, and `U` literal prefixes
  - **Identifiers**: `Ident(String)`
  - **Keywords**: `KwInt`, `KwReturn`, `KwClass`, `KwVirtual`, `KwIf`, `KwWhile`, `KwConst`, etc.
  - **Operators & Punctuators**: `Plus`, `Minus`, `Star`, `Slash`, `Percent`, `AmpAmp`, `PipePipe`, `Arrow`, `ColonColon`, `LBrace`, `RBrace`, etc.
  - **Control**: `Eof`
- `Span`: Represents source location ranges (`file: FileId`, `line: u32`, `col: u32`, `len: u32`).

---

## 3. Error Handling

The lexer produces `CompileError` with `ErrorKind::Lexical`:
- **Unterminated String or Character Literals**: Emits error if newline or EOF is encountered before the closing quote.
- **Invalid Number Formats**: Rejects malformed numeric literals (e.g. invalid exponent syntax, invalid binary or octal digits, or misplaced digit separators).
- **Unrecognized Characters**: Emits an error pointing to the unknown character.

---

## 4. Real Input & Token Output Example

This example shows how the lexer records positions and preserves integer spelling.

### Input C++ Source
```cpp
int main() {
    int a = 10 + 20;
    return a;
}
```

### Resulting Token Stream
```text
KwInt at 1:1 (3 bytes)
Ident("main") at 1:5 (4 bytes)
LParen at 1:9 (1 byte)
RParen at 1:10 (1 byte)
LBrace at 1:12 (1 byte)

KwInt at 2:5 (3 bytes)
Ident("a") at 2:9 (1 byte)
Assign at 2:11 (1 byte)
IntLiteral(10, "10") at 2:13 (2 bytes)
Plus at 2:16 (1 byte)
IntLiteral(20, "20") at 2:18 (2 bytes)
Semi at 2:20 (1 byte)

KwReturn at 3:5 (6 bytes)
Ident("a") at 3:12 (1 byte)
Semi at 3:13 (1 byte)

RBrace at 4:1 (1 byte)
Eof at 4:2 (0 bytes)
```
