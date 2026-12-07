import { describe, it, expect } from 'vitest';
import { markdownToHtml, htmlToMarkdown } from './markdown';

describe('Markdown Converter', () => {
  it('converts headings and paragraphs to HTML', () => {
    const md = '# Notebox Header\n\nThis is a note.';
    const html = markdownToHtml(md);
    expect(html).toContain('<h1>Notebox Header</h1>');
    expect(html).toContain('<p>This is a note.</p>');
  });

  it('converts bold and italic text', () => {
    const md = '**Bold Text** and *Italic Text*';
    const html = markdownToHtml(md);
    expect(html).toContain('<strong>Bold Text</strong>');
    expect(html).toContain('<em>Italic Text</em>');
  });

  it('converts and roundtrips underline text', () => {
    const md = 'This is <u>Underlined Text</u> in note.';
    const html = markdownToHtml(md);
    expect(html).toContain('<u>Underlined Text</u>');
    const roundtrip = htmlToMarkdown(html);
    expect(roundtrip).toContain('<u>Underlined Text</u>');
  });

  it('converts checklists and task lists into TipTap schema', () => {
    const md = '- [x] Completed task\n- [ ] Pending task';
    const html = markdownToHtml(md);
    expect(html).toContain('data-type="taskList"');
    expect(html).toContain('data-type="taskItem"');
    expect(html).toContain('data-checked="true"');
    expect(html).toContain('data-checked="false"');
  });

  it('round-trips checklists from Markdown to HTML and back to Markdown', () => {
    const md = '- [x] Completed task\n- [ ] Pending task';
    const html = markdownToHtml(md);
    const resultMd = htmlToMarkdown(html);
    expect(resultMd).toContain('- [x] Completed task');
    expect(resultMd).toContain('- [ ] Pending task');
  });

  it('converts TipTap HTML with reversed attribute ordering (data-checked before data-type)', () => {
    const tiptapHtml = '<ul data-type="taskList"><li data-checked="false" data-type="taskItem"><label><input type="checkbox"><span></span></label><div><p>Buy milk</p></div></li><li data-checked="true" data-type="taskItem"><label><input type="checkbox" checked="checked"><span></span></label><div><p>Call mom</p></div></li></ul>';
    const md = htmlToMarkdown(tiptapHtml);
    expect(md).toContain('- [ ] Buy milk');
    expect(md).toContain('- [x] Call mom');
  });

  it('converts task items with class task-list-item and raw inputs', () => {
    const rawHtml = '<ul class="task-list"><li class="task-list-item"><input type="checkbox"> Task one</li><li class="task-list-item"><input type="checkbox" checked> Task two</li></ul>';
    const md = htmlToMarkdown(rawHtml);
    expect(md).toContain('- [ ] Task one');
    expect(md).toContain('- [x] Task two');
  });

  it('preserves rich inline formatting (bold, code, italic) inside checklist items', () => {
    const md = '- [ ] Buy **whole** milk and `fresh` bread\n- [x] Read *Chapter 1*';
    const html = markdownToHtml(md);
    const roundtrip = htmlToMarkdown(html);
    expect(roundtrip).toContain('- [ ] Buy **whole** milk and `fresh` bread');
    expect(roundtrip).toContain('- [x] Read *Chapter 1*');
  });

  it('converts wiki-links [[Note Title]] and roundtrips', () => {
    const md = 'Check out [[Project Roadmap]] and [[Meeting Notes|notes]].';
    const html = markdownToHtml(md);
    expect(html).toContain('class="wiki-link"');
    expect(html).toContain('data-note-title="Project Roadmap"');

    const resultMd = htmlToMarkdown(html);
    expect(resultMd).toContain('[[Project Roadmap]]');
  });

  it('serializes image data-src to prevent base64 bloat', () => {
    const html = '<p><img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAA" data-src=".assets/images/note-1/pic.png" alt="My Photo"></p>';
    const md = htmlToMarkdown(html);
    expect(md).toContain('![My Photo](.assets/images/note-1/pic.png)');
    expect(md).not.toContain('data:image/png;base64');
  });

  it('converts code blocks', () => {
    const md = '```rust\nfn main() { println!("Hello"); }\n```';
    const html = markdownToHtml(md);
    expect(html).toContain('<pre><code');
    expect(html).toContain('println!');
  });

  it('converts blockquotes', () => {
    const md = '> Apple Notes elegance with Notepad speed.';
    const html = markdownToHtml(md);
    expect(html).toContain('<blockquote>');
    expect(html).toContain('Apple Notes elegance');
  });

  it('converts markdown tables', () => {
    const md = '| Col 1 | Col 2 |\n| --- | --- |\n| A | B |';
    const html = markdownToHtml(md);
    expect(html).toContain('<table>');
    expect(html).toContain('<th>Col 1</th>');
    expect(html).toContain('<td>A</td>');

    const roundtrip = htmlToMarkdown(html);
    expect(roundtrip).toContain('| Col 1 | Col 2 |');
    expect(roundtrip).toContain('| A | B |');
  });

  it('preserves numbered (ordered) lists across Markdown -> HTML -> Markdown round-trip', () => {
    const md = '1. First step\n2. Second step\n3. Third step';
    const html = markdownToHtml(md);
    expect(html).toContain('<ol>');
    expect(html).toContain('<li>First step</li>');

    const roundtrip = htmlToMarkdown(html);
    expect(roundtrip).toBe('1. First step\n2. Second step\n3. Third step');

    // Second save/reopen cycle remains idempotent
    const roundtrip2 = htmlToMarkdown(markdownToHtml(roundtrip));
    expect(roundtrip2).toBe(roundtrip);
  });

  it('preserves ordered lists with TipTap <p> wrappers and custom start attributes', () => {
    const tiptapHtml = '<ol start="3"><li><p><strong>Alpha</strong></p></li><li><p><em>Beta</em></p></li><li><p><code>Gamma</code></p></li></ol>';
    const md = htmlToMarkdown(tiptapHtml);
    expect(md).toBe('3. **Alpha**\n4. *Beta*\n5. `Gamma`');
  });

  it('preserves bulleted lists across save and reopen cycles', () => {
    const md = '- Apple\n- Banana with **bold** text\n- Cherry';
    const html = markdownToHtml(md);
    expect(html).toContain('<ul>');
    const roundtrip1 = htmlToMarkdown(html);
    expect(roundtrip1).toBe(md);
    const roundtrip2 = htmlToMarkdown(markdownToHtml(roundtrip1));
    expect(roundtrip2).toBe(md);
  });

  it('preserves nested lists (bullet-in-bullet, numbered-in-numbered, bullet-in-numbered, numbered-in-bullet)', () => {
    const md = [
      '1. **Instant Session Restore**',
      '   - Close Notebox at any moment',
      '   - Every tab is restored',
      '2. **Multi-level Outline**',
      '   1. Sub-step one',
      '   2. Sub-step two',
      '      - Deep bullet A',
      '      - Deep bullet B',
      '',
      '- Top bullet',
      '  - Nested bullet',
      '    - Level 3 bullet',
      '  1. Ordered inside bullet',
      '  2. Second ordered inside bullet',
    ].join('\n');

    const html1 = markdownToHtml(md);
    const md1 = htmlToMarkdown(html1);
    expect(md1).toContain('1. **Instant Session Restore**');
    expect(md1).toContain('   - Close Notebox at any moment');
    expect(md1).toContain('   - Every tab is restored');
    expect(md1).toContain('2. **Multi-level Outline**');
    expect(md1).toContain('   1. Sub-step one');
    expect(md1).toContain('   2. Sub-step two');
    expect(md1).toContain('      - Deep bullet A');
    expect(md1).toContain('- Top bullet');
    expect(md1).toContain('  - Nested bullet');
    expect(md1).toContain('    - Level 3 bullet');
    expect(md1).toContain('  1. Ordered inside bullet');
    expect(md1).toContain('  2. Second ordered inside bullet');

    // Reopen + re-save cycle preserves exact structure
    const md2 = htmlToMarkdown(markdownToHtml(md1));
    expect(md2).toBe(md1);
  });

  it('preserves nested checklists without corrupting parent bullet lists', () => {
    const md = [
      '- [ ] Parent task',
      '  - [x] Completed subtask',
      '  - [ ] Pending subtask',
    ].join('\n');
    const html = markdownToHtml(md);
    expect(html).toContain('data-type="taskList"');
    const md1 = htmlToMarkdown(html);
    expect(md1).toBe(md);
    const md2 = htmlToMarkdown(markdownToHtml(md1));
    expect(md2).toBe(md);
  });

  it('preserves Welcome to Notebox numbered list + nested bullets + checklist without mutation', () => {
    const welcomeSnippet = [
      '### ✨ What Makes Notebox Special?',
      '',
      '1. **Instant Session Restore (Notepad-style)**',
      '   - Close Notebox at any moment — even without saving!',
      '   - Every tab, unsaved scratch note, cursor position, and scroll location is restored instantly.',
      '2. **Personalization & Color Palettes**',
      '   - 6 beautiful theme palettes.',
      '',
      '- [x] Download and open Notebox',
      '- [ ] Try creating a checklist with **Ctrl+Shift+C**',
    ].join('\n');

    const roundtrip = htmlToMarkdown(markdownToHtml(welcomeSnippet));
    expect(roundtrip).toContain('1. **Instant Session Restore (Notepad-style)**');
    expect(roundtrip).toContain('   - Close Notebox at any moment — even without saving!');
    expect(roundtrip).toContain('2. **Personalization & Color Palettes**');
    expect(roundtrip).toContain('   - 6 beautiful theme palettes.');
    expect(roundtrip).toContain('- [x] Download and open Notebox');
    expect(roundtrip).toContain('- [ ] Try creating a checklist with **Ctrl+Shift+C**');
  });

  it('does not corrupt literal list HTML tags inside fenced code blocks', () => {
    const html = '<pre><code>&lt;ol&gt;\n  &lt;li&gt;literal&lt;/li&gt;\n&lt;/ol&gt;</code></pre>';
    const md = htmlToMarkdown(html);
    expect(md).toContain('<ol>');
    expect(md).toContain('<li>literal</li>');
    expect(md).toContain('</ol>');
  });

  it('preserves block separation for bare top-level TipTap images followed by blockquotes, paragraphs, or images', () => {
    const welcomeHtml = '<img src="/welcome-banner.jpg" alt="Welcome to Notebox"><blockquote><p>🪶 <em>Your notes</em></p></blockquote>';
    expect(htmlToMarkdown(welcomeHtml)).toBe('![Welcome to Notebox](/welcome-banner.jpg)\n\n> 🪶 *Your notes*');

    const imgParaHtml = '<img src="data:image/png;base64,AAA" data-src=".assets/images/n1/p.png" alt="Photo"><p>Caption text</p>';
    expect(htmlToMarkdown(imgParaHtml)).toBe('![Photo](.assets/images/n1/p.png)\n\nCaption text');

    const twoImgsHtml = '<img src="a.png" alt="A"><img src="b.png" alt="B">';
    expect(htmlToMarkdown(twoImgsHtml)).toBe('![A](a.png)\n\n![B](b.png)');

    const inlineImgHtml = '<p>Before <img src="x.png" alt="X"> after</p>';
    expect(htmlToMarkdown(inlineImgHtml)).toBe('Before ![X](x.png) after');
  });

  it('separates blockquotes and fenced code blocks nested inside list items', () => {
    const quotedLi = '<ul><li><p>Item</p><blockquote><p>Quoted line</p></blockquote></li></ul>';
    expect(htmlToMarkdown(quotedLi)).toBe('- Item\n  > Quoted line');

    const codeLi = '<ul><li><p>Item</p><pre><code>const a = 1;</code></pre></li></ul>';
    const codeMd = htmlToMarkdown(codeLi);
    expect(codeMd).toContain('- Item\n  ```');
    expect(codeMd).toContain('const a = 1;');
  });
});
