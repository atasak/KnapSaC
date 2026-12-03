# A heading

Nothing on this page is a problem.

## Second part

## Second part

Links to [the first](#second-part) and [the second](#second-part-1) of these
headings, and to [a heading with code](#the-step-command), to
[smart punctuation](#dont-stop--ever), to [a given id](#given), to
[a term](#a-term) and to [an HTML anchor](#html-anchor) and
[another](#inline-anchor).

## The `step` command

## Don't stop -- ever...

## With an id {#given}

A term
: Its definition.

<a id="html-anchor"></a>

Text with <a name="inline-anchor"></a> an anchor.

External links are not checked: [web](https://example.com/missing),
[mail](mailto:a@example.com), [absolute](/missing.md) and
<https://example.com/also>.

An [image](diagram.svg), a [folder](other/), a
[link with a split
text](other/nested.md#nested-page) and an anchor in a file that is not Markdown,
[here](diagram.svg#not-checked).

Links into the API reference are not checked: [api](api/missing.html#x).

Brackets that are not links: [not defined], [ ], a footnote[^note] and a
task list:

- [ ] open
- [x] done

| Table | Link |
|---|---|
| a | [nested](other/nested.md) |

> A quote with [a link](other/nested.md#nested-page).

Code is skipped:

```markdown
[missing](missing.md) [ref][x]
```

    [missing](indented.md)

`[missing](inline.md)`

<!-- [missing](comment.md) -->

[^note]: The footnote.
