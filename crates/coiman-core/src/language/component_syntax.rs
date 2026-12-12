//! Colors for Vue and Svelte components (syntect's own set has neither).
//!
//! The two share one grammar for tags, scripts and styles, and differ in how code is written
//! into the markup. It reads a line at a time and forgives what it can't place: `</script>`
//! ends a script and a closing tag ends an expression, whatever is still open in them, so a
//! slip stays near where it was made.

/// Syntax definitions for `.vue` and `.svelte` files.
pub fn syntaxes() -> [String; 2] {
    [[VUE, MARKUP, SCRIPT, STYLE].concat(), [SVELTE, MARKUP, SCRIPT, STYLE].concat()]
}

const VUE: &str = r#"%YAML 1.2
---
name: Vue
file_extensions: [vue]
scope: text.html.vue
contexts:
  main:
    - match: '(<)(template)(?=\s[^>]*\blang\s*=\s*["'']?(?:pug|jade)\b)'
      captures:
        1: punctuation.definition.tag.begin.html
        2: entity.name.tag.html
      push: pug-tag
    - include: tags
    - match: '\{\{'
      scope: punctuation.section.embedded.begin.vue
      push: mustache
    - include: prose
  mustache:
    - match: '\}\}'
      scope: punctuation.section.embedded.end.vue
      pop: true
    - include: code
  # A template in another language is left plain.
  pug-tag:
    - match: '>'
      scope: punctuation.definition.tag.end.html
      set: pug
    - include: attributes
  pug:
    - match: '(?=</template\s*>)'
      pop: true
    - include: prose
  # `:prop`, `@event`, `#slot` and `v-directive` hold code, up to the closing quote.
  attributes:
    - match: '((?:v-[\w-]|[:@#.])(?:[^\s=>"''/]|/(?!>))*)\s*(=)\s*(")'
      captures:
        1: entity.other.attribute-name.directive.vue
        2: punctuation.separator.key-value.html
        3: punctuation.section.embedded.begin.vue
      push: [directive-end, directive-code]
      with_prototype:
        - match: '(?=")'
          pop: true
    - match: '((?:v-[\w-]|[:@#.])(?:[^\s=>"''/]|/(?!>))*)\s*(=)\s*('')'
      captures:
        1: entity.other.attribute-name.directive.vue
        2: punctuation.separator.key-value.html
        3: punctuation.section.embedded.begin.vue
      push: [directive-end, directive-code]
      with_prototype:
        - match: '(?='')'
          pop: true
    - include: plain-attributes
  directive-code:
    - include: code
  directive-end:
    - match: '["'']'
      scope: punctuation.section.embedded.end.vue
      pop: true
  # A plain attribute's value is only text.
  value-code: []
"#;

const SVELTE: &str = r#"%YAML 1.2
---
name: Svelte
file_extensions: [svelte]
scope: text.html.svelte
contexts:
  main:
    - include: tags
    - include: braced
    - include: prose
  braced:
    - match: '(\{)\s*([#:/@](?:if|else(?:\s+if)?|each|await|then|catch|key|snippet|render|html|const|debug|attach))\b'
      captures:
        1: punctuation.section.embedded.begin.svelte
        2: keyword.control.svelte
      push: braced-code
    - match: '\{'
      scope: punctuation.section.embedded.begin.svelte
      push: braced-code
  braced-code:
    - match: '\}'
      scope: punctuation.section.embedded.end.svelte
      pop: true
    - match: '(?<![.\w$])(?:then|catch)(?=\s+[\w$\[{]|\s*\})'
      scope: keyword.control.svelte
    - include: code
  attributes:
    - include: braced
    - include: plain-attributes
  value-code:
    - match: '\{'
      scope: punctuation.section.embedded.begin.svelte
      push: value-braced-code
  value-braced-code:
    - clear_scopes: 1
    - include: braced-code
"#;

const MARKUP: &str = r#"
  tags:
    - match: '<!--'
      scope: punctuation.definition.comment.begin.html
      push: html-comment
    - match: '(<)((?i:script))(?=[\s/>])'
      captures:
        1: punctuation.definition.tag.begin.html
        2: entity.name.tag.script.html
      push: script-tag
    - match: '(<)((?i:style))(?=[\s/>])'
      captures:
        1: punctuation.definition.tag.begin.html
        2: entity.name.tag.style.html
      push: style-tag
    - match: '(</?)([A-Za-z][\w:.-]*)'
      captures:
        1: punctuation.definition.tag.begin.html
        2: entity.name.tag.html
      push: tag
  html-comment:
    - meta_scope: comment.block.html
    - match: '-->'
      pop: true
  tag:
    - include: tag-end
    - include: attributes
  tag-end:
    - match: '/?>'
      scope: punctuation.definition.tag.end.html
      pop: true
    # Another tag starts: this one was never closed.
    - match: '(?=<)'
      pop: true
  script-tag:
    - match: '\b(lang|type)\s*(=)\s*(["'']?(?:ts|tsx|typescript|text/typescript)["'']?)(?=[\s/>])'
      captures:
        1: entity.other.attribute-name.html
        2: punctuation.separator.key-value.html
        3: string.quoted.html
      set: typescript-tag
    - match: '(?<!/)>'
      scope: punctuation.definition.tag.end.html
      set: script
      with_prototype:
        - match: '(?=</(?i:script)[\s>])'
          pop: true
    - include: tag-end
    - include: attributes
  typescript-tag:
    - match: '(?<!/)>'
      scope: punctuation.definition.tag.end.html
      set: typescript
      with_prototype:
        - match: '(?=</(?i:script)[\s>])'
          pop: true
    - include: tag-end
    - include: attributes
  style-tag:
    - match: '\b(lang|type)\s*(=)\s*(["'']?(?:text/)?(?:scss|sass|less|stylus|styl)["'']?)(?=[\s/>])'
      captures:
        1: entity.other.attribute-name.html
        2: punctuation.separator.key-value.html
        3: string.quoted.html
      set: scss-tag
    - match: '(?<!/)>'
      scope: punctuation.definition.tag.end.html
      set: style
      with_prototype:
        - match: '(?=</(?i:style)[\s>])'
          pop: true
    - include: tag-end
    - include: attributes
  scss-tag:
    - match: '(?<!/)>'
      scope: punctuation.definition.tag.end.html
      set: scss
      with_prototype:
        - match: '(?=</(?i:style)[\s>])'
          pop: true
    - include: tag-end
    - include: attributes
  plain-attributes:
    - match: '(=)\s*([^\s"''=<>`{]+)'
      captures:
        1: punctuation.separator.key-value.html
        2: string.unquoted.html
    - match: '"'
      scope: punctuation.definition.string.begin.html
      push: value-double
    - match: "'"
      scope: punctuation.definition.string.begin.html
      push: value-single
    - match: '(?:[^\s=<>"''/{}]|/(?!>))+'
      scope: entity.other.attribute-name.html
  value-double:
    - meta_scope: string.quoted.double.html
    - match: '"'
      scope: punctuation.definition.string.end.html
      pop: true
    - include: entity
    - include: value-code
  value-single:
    - meta_scope: string.quoted.single.html
    - match: "'"
      scope: punctuation.definition.string.end.html
      pop: true
    - include: entity
    - include: value-code
  entity:
    - match: '&(?:#\d+|#[xX][\da-fA-F]+|\w+);'
      scope: constant.character.entity.html
  prose:
    - include: entity
    - match: '[()\[\]{}]+'
      scope: meta.prose.html
"#;

/// JavaScript, with TypeScript's words added where the script says it's TypeScript. `code` is
/// JavaScript between braces or quotes in the markup, where braces are counted.
const SCRIPT: &str = r#"
  code:
    # A closing tag, or a line that starts with a tag: the expression was never closed.
    - match: '(?=</[A-Za-z])'
      pop: true
    - match: '^(?=\s*<[A-Za-z!])'
      pop: true
    - match: '\{'
      scope: punctuation.section.braces.begin.js
      push: braces
    - include: script
  braces:
    - match: '\}'
      scope: punctuation.section.braces.end.js
      pop: true
    - include: code
  typescript:
    - match: '(?<![.\w$])(?:type|interface|enum|namespace|abstract|declare|implements|readonly|private|protected|public|override|satisfies|keyof|infer|is|asserts|unique|accessor)(?=\s+[\w$\[{#*])'
      scope: keyword.other.ts
    - match: '(?<![.\w$])(?:string|number|boolean|any|unknown|never|object|symbol|bigint)(?![\w$])(?!\s*(?:\??:|[(.]))'
      scope: support.type.primitive.ts
    - match: '(?<![.\w$])void(?=\s*(?:[;{,)>|\]=]|$))'
      scope: support.type.primitive.ts
    - include: script
  script:
    - match: '/\*'
      scope: punctuation.definition.comment.begin.js
      push: block-comment
    - match: '//'
      scope: punctuation.definition.comment.js
      push: line-comment
    - match: "'"
      scope: punctuation.definition.string.begin.js
      push: js-single
    - match: '"'
      scope: punctuation.definition.string.begin.js
      push: js-double
    - match: '`'
      scope: punctuation.definition.string.begin.js
      push: js-template
    # A slash starts a regular expression only where a value can.
    - match: '([=(,:\[!&|?;])\s*(/(?![/*])(?:[^/\\\[\n]|\\.|\[(?:[^\]\\\n]|\\.)*\])+/[dgimsuvy]*)'
      captures:
        1: keyword.operator.js
        2: string.regexp.js
    - match: '(?<![.\w$])(return|case|typeof)\s+(/(?![/*])(?:[^/\\\[\n]|\\.|\[(?:[^\]\\\n]|\\.)*\])+/[dgimsuvy]*)'
      captures:
        1: keyword.js
        2: string.regexp.js
    - match: '(?<![\w$])(?:0[xX][\da-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|(?:\d[\d_]*(?:\.[\d_]*)?|\.\d[\d_]*)(?:[eE][+-]?\d+)?)n?'
      scope: constant.numeric.js
    - match: '\.{3}'
      scope: keyword.operator.spread.js
    - match: '(\??\.)\s*(#?[\p{L}_$][\w$]*)(?=\s*\(|<[^()]*>\()'
      captures:
        1: punctuation.accessor.js
        2: entity.name.function.js
    - match: '(\??\.)\s*(#?[\p{L}_$][\w$]*)'
      captures:
        1: punctuation.accessor.js
        2: variable.other.property.js
    - match: '(?<![\w$])(new)\s+([\p{L}_$][\w$]*)'
      captures:
        1: keyword.js
        2: entity.name.type.js
    - match: '(?<![\w$])default(?![\w$])'
      scope: keyword.js
    - match: '(?<![\w$])(?:await|break|case|catch|class|const|continue|debugger|delete|do|else|export|extends|finally|for|function|if|import|in|instanceof|let|new|return|switch|throw|try|typeof|var|void|while|with|yield)(?![\w$])(?!\s*:)'
      scope: keyword.js
    # Words that are only sometimes keywords.
    - match: '(?<![\w$])(?:as|from|get|of|set|static)(?=\s+[\w$\[{"''#*`(]|["''])'
      scope: keyword.js
    - match: '(?<![\w$])async(?=\s+[\w$\[*]|\s*\()'
      scope: keyword.js
    - match: '(?<![\w$])(?:true|false|null|undefined|NaN|Infinity)(?![\w$])(?!\s*:)'
      scope: constant.language.js
    - match: '(?<![\w$])(?:this|super|arguments|module|console|window|document)(?![\w$])(?!\s*:)'
      scope: variable.language.js
    # A name given a function, and a function called or declared.
    - match: '[\p{L}_$][\w$]*(?=\s*=\s*(?:async\s*)?(?:function\b|\([^()]*\)\s*(?::[^=]+)?=>|[\w$]+\s*=>))'
      scope: entity.name.function.js
    - match: '#?[\p{L}_$][\w$]*(?=\s*\(|<[^()]*>\()'
      scope: entity.name.function.js
    - match: '[A-Z_][A-Z\d_]+(?![\w$])'
      scope: variable.other.constant.js
    - match: '[A-Z][\w$]*'
      scope: entity.name.type.js
    - match: '#?[\p{L}_$][\w$]*'
      scope: variable.other.readwrite.js
    - match: '[-+*/%=<>!&|?~^]'
      scope: keyword.operator.js
  block-comment:
    - meta_scope: comment.block.js
    - match: '\*/'
      pop: true
  line-comment:
    - meta_scope: comment.line.double-slash.js
    - match: '$\n?'
      pop: true
  js-single:
    - meta_scope: string.quoted.single.js
    - match: '\\(?:.|\n)'
      scope: constant.character.escape.js
    - match: "'|$\\n?"
      scope: punctuation.definition.string.end.js
      pop: true
  js-double:
    - meta_scope: string.quoted.double.js
    - match: '\\(?:.|\n)'
      scope: constant.character.escape.js
    - match: '"|$\n?'
      scope: punctuation.definition.string.end.js
      pop: true
  js-template:
    - meta_scope: string.template.js
    - match: '\\(?:.|\n)'
      scope: constant.character.escape.js
    - match: '`'
      scope: punctuation.definition.string.end.js
      pop: true
    - match: '\$\{'
      scope: punctuation.definition.template-expression.begin.js
      push: template-code
  template-code:
    - clear_scopes: 1
    - include: braces
"#;

/// CSS, nested or not, with what Sass and Less add: `$names`, `#{}` and, where the style says
/// it's one of them, `//` comments.
const STYLE: &str = r#"
  scss:
    - match: '//'
      scope: punctuation.definition.comment.css
      push: line-comment
    - include: style
  style:
    - include: css-text
    # `name: value`, told from a selector such as `a:hover` by the space, or by how it ends.
    - match: '((?:--|[$]|@(?!page\b))?[A-Za-z_-][\w-]*)\s*(:)(?=\s|[^\s:](?:[^;{}#\n]|#\{[^}]*\}|#)*(?:[;}]|(?<!,)$))'
      captures:
        1: support.type.property-name.css
        2: punctuation.separator.key-value.css
      push: css-value
    - match: '@[\w-]+'
      scope: keyword.other.at-rule.css
      push: css-at-rule
    - match: '\.-?[A-Za-z_][\w-]*'
      scope: entity.other.attribute-name.class.css
    - match: '#-?[A-Za-z_][\w-]*'
      scope: entity.other.attribute-name.id.css
    - match: '::?[A-Za-z-][\w-]*'
      scope: entity.other.attribute-name.pseudo.css
    - match: '(\[)\s*([\w-]+)'
      captures:
        2: entity.other.attribute-name.css
    - include: css-number
    - match: '[&*]'
      scope: entity.name.tag.css
    - match: '[$][\w-]+'
      scope: variable.other.css
    - match: '[A-Za-z_][\w-]*'
      scope: entity.name.tag.css
    - match: '[>+~]'
      scope: keyword.operator.combinator.css
  css-text:
    - match: '/\*'
      scope: punctuation.definition.comment.begin.css
      push: block-comment
    - match: "'"
      scope: punctuation.definition.string.begin.css
      push: js-single
    - match: '"'
      scope: punctuation.definition.string.begin.css
      push: js-double
    - match: '#\{'
      scope: punctuation.section.interpolation.begin.css
      push: css-interpolation
  css-interpolation:
    - match: '\}'
      scope: punctuation.section.interpolation.end.css
      pop: true
    - include: css-values
  css-number:
    - match: '([-+]?(?:\d+(?:\.\d+)?|\.\d+))(%|[A-Za-z]+)?(?![\w-])'
      captures:
        1: constant.numeric.css
        2: support.type.unit.css
  # The next declaration or rule starts: this one had no semicolon, as Sass and Stylus allow.
  css-next:
    - match: '^(?=\s*(?:[.&@]|[$]?[\w-]+\s*:\s))'
      pop: true
  css-value:
    - match: ';'
      scope: punctuation.terminator.css
      pop: true
    - include: css-next
    - include: css-values
    - match: '(?=[{})])'
      pop: true
  css-at-rule:
    - match: ';'
      scope: punctuation.terminator.css
      pop: true
    - include: css-next
    - match: '\b(?:and|or|not|only|from|as|with|in|through|to|if)\b(?!-)'
      scope: keyword.operator.css
    - include: css-values
    - match: '(?=[{})])'
      pop: true
  css-parens:
    - match: '\)'
      pop: true
    - match: '(?=[;{}])'
      pop: true
    - match: '([$]?[\w-]+)\s*(:)'
      captures:
        1: support.type.property-name.css
        2: punctuation.separator.key-value.css
    - include: css-values
  css-values:
    - include: css-text
    # Never valid in a plain CSS value, so it is Sass or Less writing a comment.
    - match: '//'
      scope: punctuation.definition.comment.css
      push: line-comment
    - match: '![\w-]+'
      scope: keyword.other.important.css
    - match: '#(?:[\da-fA-F]{8}|[\da-fA-F]{6}|[\da-fA-F]{3,4})\b'
      scope: string.other.color.css
    - include: css-number
    - match: '(?:--|[$@])[\w-]+'
      scope: variable.other.css
    - match: '(url)\(([^"'')]+)\)'
      captures:
        1: support.function.css
        2: string.unquoted.url.css
    - match: '[A-Za-z_-][\w.-]*(?=\()'
      scope: support.function.css
    - match: '\('
      push: css-parens
    - match: '[A-Za-z_-][\w-]*'
      scope: support.constant.property-value.css
"#;

#[cfg(test)]
mod tests {
    use crate::appearance::theme::Color;
    use crate::editor::buffer::Buffer;
    use crate::language::highlight::Highlighter;

    const KEYWORD: u32 = 0x569cd6;
    const CONTROL: u32 = 0xc586c0;
    const STRING: u32 = 0xce9178;
    const COMMENT: u32 = 0x6a9955;
    const NUMBER: u32 = 0xb5cea8;
    const FUNCTION: u32 = 0xdcdcaa;
    const TYPE: u32 = 0x4ec9b0;
    const VARIABLE: u32 = 0x9cdcfe;
    const TAG: u32 = 0x569cd6;
    const ATTRIBUTE: u32 = 0x9cdcfe;
    const PLAIN: u32 = 0xcccccc;

    #[test]
    fn both_grammars_load() {
        for text in super::syntaxes() {
            syntect::parsing::SyntaxDefinition::load_from_str(&text, true, None).unwrap();
        }
        assert!(Highlighter::new("vue", true).is_active());
        assert!(Highlighter::new("svelte", true).is_active());
    }

    /// Checks `text`'s colors. Each entry of `expected` is a line of it (from 1), a part of
    /// that line and the color all of that part has.
    #[track_caller]
    fn check(extension: &str, text: &str, expected: &[(usize, &str, u32)]) {
        let buf = Buffer::new(text);
        let mut hl = Highlighter::new(extension, true);
        let mut wrong = Vec::new();
        for &(line, part, color) in expected {
            let chars: Vec<char> = buf.line_text(line - 1).chars().collect();
            let colors: Vec<Color> =
                hl.spans(&buf, line - 1).unwrap().iter().flat_map(|s| std::iter::repeat_n(s.color, s.len)).collect();
            let part: Vec<char> = part.chars().collect();
            let at = chars.windows(part.len()).position(|w| w == part).expect("the part is on the line");
            let found = &colors[at..at + part.len()];
            let want = Color::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8);
            if found.iter().any(|c| *c != want) {
                wrong.push(format!("{line}: {:?} is {found:?}, not {want:?}", part.iter().collect::<String>()));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_vue_component() {
        let text = r##"<script setup lang="ts">
import { ref, type Ref } from 'vue'
interface Props { title?: string; done: boolean }
const LIMIT = 10 // isn't {{ closed
const count: Ref<number> = ref<number>(0)
const label = `${count.value} of "${LIMIT}"`
const tidy = (s: string): string => s.replace(/["'<]/g, '</b>')
/* a comment
   {{ over }} lines */
</script>

<template>
  <!-- {{ a comment }} -->
  <MyList v-for="item in items" :key="item.id" class="a b" @click.prevent="open(item, 'x')">
    It's {{ count > 1 ? 'many' : label }} &amp; (more) <b>bold</b>
    <input v-if="a < 2 && b > 3" :style="{ width: `${w}px` }" disabled />
    <template #row="{ cell }">{{ {a: {b: 1}} }} text</template>
  </MyList>
</template>

<style scoped lang="scss">
$pad: 4px; // isn't open
.card:hover, a { color: #fff; width: calc(100% - 2em); &:focus { margin: $pad } }
@media (min-width: 600px) { #top { background: url(//x.test/a.png) } }
</style>
<i18n>after</i18n>
"##;
        check(
            "vue",
            text,
            &[
                (1, "script", TAG),
                (1, "setup", ATTRIBUTE),
                (1, "\"ts\"", STRING),
                (2, "import", KEYWORD),
                (2, "type", KEYWORD),
                (2, "Ref", TYPE),
                (2, "from", KEYWORD),
                (2, "'vue'", STRING),
                (3, "interface", KEYWORD),
                (3, "Props", TYPE),
                (3, "string", TYPE),
                (4, "const", KEYWORD),
                (4, "10", NUMBER),
                (4, "// isn't {{ closed", COMMENT),
                (5, "number", TYPE),
                (5, "ref", FUNCTION),
                (6, "value", VARIABLE),
                (6, " of \"", STRING),
                (7, "const", KEYWORD),
                (7, "tidy", FUNCTION),
                (7, "replace", FUNCTION),
                (7, "/[\"'<]/g", STRING),
                (7, "'</b>'", STRING),
                (9, "{{ over }} lines */", COMMENT),
                (10, "script", TAG),
                (12, "template", TAG),
                (13, "{{ a comment }} -->", COMMENT),
                (14, "MyList", TAG),
                (14, "v-for", ATTRIBUTE),
                (14, "in", KEYWORD),
                (14, ":key", ATTRIBUTE),
                (14, "id", VARIABLE),
                (14, "\"a b\"", STRING),
                (14, "@click.prevent", ATTRIBUTE),
                (14, "open", FUNCTION),
                (14, "'x'", STRING),
                (15, "It's", PLAIN),
                (15, "count", VARIABLE),
                (15, "1", NUMBER),
                (15, "'many'", STRING),
                (15, "(more)", PLAIN),
                (15, "bold", PLAIN),
                (16, "input", TAG),
                (16, "2", NUMBER),
                (16, "3", NUMBER),
                (16, "width", VARIABLE),
                (16, "px`", STRING),
                (16, "disabled", ATTRIBUTE),
                (17, "#row", ATTRIBUTE),
                (17, "cell", VARIABLE),
                (17, "1", NUMBER),
                (17, " text", PLAIN),
                (19, "template", TAG),
                (21, "\"scss\"", STRING),
                (22, "$pad", VARIABLE),
                (22, "4", NUMBER),
                (22, "// isn't open", COMMENT),
                (23, ".card:hover", ATTRIBUTE),
                (23, "color", VARIABLE),
                (23, "#fff", STRING),
                (23, "calc", FUNCTION),
                (23, "2", NUMBER),
                (23, "margin", VARIABLE),
                (24, "@media", KEYWORD),
                (24, "min-width", VARIABLE),
                (24, "600", NUMBER),
                (24, "#top", ATTRIBUTE),
                (24, "//x.test/a.png", STRING),
                (25, "style", TAG),
                (26, "i18n", TAG),
                (26, "after", PLAIN),
            ],
        );
    }

    #[test]
    fn a_svelte_component() {
        let text = r##"<script lang="ts">
  // isn't {#if} closed
  let { items = [] }: { items: string[] } = $props();
  const total = $derived(items.length);
</script>

{#if total < 3 && ok}
  <button on:click={() => (total > 1 ? go('}') : null)} class="big {on ? "x" : 'y'} b" {disabled}>It's on</button>
{:else if other}
  {#each items as { id, name }, i (id)}
    <Row {...rest} bind:value={name} title=plain /> text (a
  {/each}
{:else}
  {@html `<b>${name}</b>`} {name}
{/if}
{#await load() then value}<p>{value}</p>{/await}

<style>
  p:hover { color: red; }
  @media print { p { margin: 0 } }
</style>
"##;
        check(
            "svelte",
            text,
            &[
                (2, "// isn't {#if} closed", COMMENT),
                (3, "let", KEYWORD),
                (3, "string", TYPE),
                (3, "$props", FUNCTION),
                (4, "length", VARIABLE),
                (5, "script", TAG),
                (7, "#if", CONTROL),
                (7, "total", VARIABLE),
                (7, "3", NUMBER),
                (7, "ok", VARIABLE),
                (8, "button", TAG),
                (8, "on:click", ATTRIBUTE),
                (8, "1", NUMBER),
                (8, "'}'", STRING),
                (8, "null", KEYWORD),
                (8, "class", ATTRIBUTE),
                (8, "\"big ", STRING),
                (8, " b\"", STRING),
                (8, "disabled", VARIABLE),
                (8, "It's on", PLAIN),
                (9, ":else if", CONTROL),
                (10, "#each", CONTROL),
                (10, "as", KEYWORD),
                (10, "name", VARIABLE),
                (11, "Row", TAG),
                (11, "rest", VARIABLE),
                (11, "bind:value", ATTRIBUTE),
                (11, "plain", STRING),
                (11, "text (a", PLAIN),
                (12, "/each", CONTROL),
                (14, "@html", CONTROL),
                (14, "<b>", STRING),
                (14, "name", VARIABLE),
                (14, "</b>`", STRING),
                (15, "/if", CONTROL),
                (16, "#await", CONTROL),
                (16, "load", FUNCTION),
                (16, "then", CONTROL),
                (16, "value", VARIABLE),
                (16, "/await", CONTROL),
                (18, "style", TAG),
                (19, "p", TAG),
                (19, ":hover", ATTRIBUTE),
                (19, "color", VARIABLE),
                (20, "@media", KEYWORD),
                (20, "margin", VARIABLE),
                (21, "style", TAG),
            ],
        );
    }

    #[test]
    fn each_block_is_read_by_its_lang() {
        // Plain JavaScript has no types, plain CSS no `//` comments; Sass needs no semicolons.
        let text = "<template lang=\"pug\">\np it's {{ a }} <b\n</template>\n<script>\nlet string = 4 / 2 / 1\n</script>\n<style>\n\
                    a { b: url(//c); } // d { }\n</style>\n<style lang=\"sass\">\n.a\n  width: 1px // e\n  color: red\n</style>\n<p :a='b(\"c\")'\n  id=\"d\">e</p>\n";
        check(
            "vue",
            text,
            &[
                (2, "p it's {{ a }} <b", PLAIN),
                (3, "template", TAG),
                (5, "string", VARIABLE),
                (5, "2", NUMBER),
                (8, "d", TAG),
                (11, ".a", ATTRIBUTE),
                (12, "width", VARIABLE),
                (12, "// e", COMMENT),
                (13, "color", VARIABLE),
                (14, "style", TAG),
                (15, "b", FUNCTION),
                (15, "\"c\"", STRING),
                (16, "id", ATTRIBUTE),
                (16, "e", PLAIN),
            ],
        );
    }

    /// Half-typed code colors what comes after it as if it had been finished.
    #[test]
    fn unfinished_code_stays_where_it_is() {
        check(
            "vue",
            "<template>\n  <p>{{ count.\n  <b>x</b>\n  <p>{{ {a: </p> y\n  <i :a=\"{ b: 'c\" id=\"d\">z</i>\n  <u\n  <s>w</s>\n\
             </template>\n<script>\nlet a = `open ${ {\n</script>\n<style>\n.a { color: /* open\n</style>\n<p>end</p>\n",
            &[
                (3, "b", TAG),
                (3, "x", PLAIN),
                (4, "y", PLAIN),
                (5, "id", ATTRIBUTE),
                (5, "\"d\"", STRING),
                (5, "z", PLAIN),
                (7, "s", TAG),
                (7, "w", PLAIN),
                (9, "script", TAG),
                (11, "script", TAG),
                (12, "style", TAG),
                (14, "style", TAG),
                (15, "end", PLAIN),
            ],
        );
        check(
            "svelte",
            "{#if a < b\n<p>x</p>\n{/if}\n<p>{name</p>\n<i a={b</i>\n<b>y</b>\n",
            &[(2, "p", TAG), (2, "x", PLAIN), (3, "/if", CONTROL), (6, "b", TAG), (6, "y", PLAIN)],
        );
    }

    #[test]
    fn brackets_in_prose_and_strings_are_text() {
        let buf = Buffer::new("<p title=\"(\" :a=\"f(1)\">:) {{ g(`(${h(2)}`) }}</p>");
        let mut hl = Highlighter::new("vue", true);
        let text = buf.line_text(0);
        let literal: Vec<bool> = text
            .char_indices()
            .filter(|(_, c)| "()".contains(*c))
            .map(|(i, _)| hl.is_literal_at(&buf, 0, i).unwrap())
            .collect();
        // title's (, f's ( and ), the smile, g's (, the template's (, h's ( and ), g's ).
        assert_eq!(literal, [true, false, false, true, false, true, false, false, false]);
        hl.set_rainbow(true);
        let unexpected = crate::appearance::theme::current().palette.bracket_unexpected;
        assert!(hl.spans(&buf, 0).unwrap().iter().all(|s| s.color != unexpected));
    }
}
