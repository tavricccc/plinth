# Markdown Reference

## Headings & Paragraphs

```markdown
# Heading 1
## Heading 2
### Heading 3
```

## Emphasis & Inline Formatting

- **Bold**: `**text**` (`Ctrl+B`)
- *Italic*: `*text*` (`Ctrl+I`)
- <u>Underline</u>: `<u>text</u>`
- ~~Strikethrough~~: `~~text~~` (`Ctrl+Shift+X`)
- ==Highlight==: `==text==` (`Ctrl+Shift+H`)
- `Inline code`: `` `code` `` (`Ctrl+E`)
- Inline math: `$E = mc^2$`

## Lists & Tasks

```markdown
- Bulleted item
1. Ordered item
- [ ] Unchecked task
- [x] Completed task
```

## Links, Wiki Links & Images

- Standard link: `[label](https://example.com)`
- Wiki link: `[[Note Name]]` or `[[Note Name#Heading|Alias]]`
- Image: `![alt](path/to/image.png)`

## Quotes, Callouts & Code Blocks

```markdown
> Blockquote

> [!NOTE]
> Callout body (`NOTE`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`)
```

````markdown
```rust
fn main() {
    println!("Hello, Dayleaf!");
}
```
````

## Math Blocks, Tables, Footnotes & TOC

```markdown
$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

| Column A | Column B |
| --- | --- |
| Cell 1 | Cell 2 |

Reference[^1]

[^1]: Footnote text

[TOC]
```
