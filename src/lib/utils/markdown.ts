import { marked } from 'marked';

// Configure marked with GitHub Flavored Markdown (GFM)
marked.setOptions({
  gfm: true,
  breaks: true,
});

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#039;');
}

function unescapeHtml(text: string): string {
  return text
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#039;/g, "'")
    .replace(/&nbsp;/g, ' ');
}

function findMatchingCloseTag(
  html: string,
  tagName: string,
  contentStart: number,
): { closeStart: number; closeEnd: number } | null {
  const tokenRegex = new RegExp(`<(\\/)?${tagName}\\b[^>]*>`, 'gi');
  tokenRegex.lastIndex = contentStart;
  let depth = 1;
  let match: RegExpExecArray | null;
  while ((match = tokenRegex.exec(html)) !== null) {
    const isClose = Boolean(match[1]);
    const isSelfClosing = !isClose && /\/\s*>$/.test(match[0]);
    if (isSelfClosing) continue;
    depth += isClose ? -1 : 1;
    if (depth === 0) {
      return { closeStart: match.index, closeEnd: tokenRegex.lastIndex };
    }
  }
  return null;
}

function convertMarkedTaskLists(html: string): string {
  const ulOpenRegex = /<ul\b([^>]*)>/gi;
  let out = '';
  let cursor = 0;
  let match: RegExpExecArray | null;

  while ((match = ulOpenRegex.exec(html)) !== null) {
    const openStart = match.index;
    const attrs = match[1] || '';
    const contentStart = ulOpenRegex.lastIndex;
    const closeInfo = findMatchingCloseTag(html, 'ul', contentStart);
    if (!closeInfo) {
      break;
    }

    out += html.slice(cursor, openStart);
    const inner = html.slice(contentStart, closeInfo.closeStart);
    const { convertedInner, hasDirectTaskItem } = convertDirectListItemsForTaskList(inner);
    const finalAttrs =
      hasDirectTaskItem && !/data-type=["']taskList["']/i.test(attrs)
        ? ` data-type="taskList"${attrs}`
        : attrs;
    out += `<ul${finalAttrs}>${convertedInner}</ul>`;
    cursor = closeInfo.closeEnd;
    ulOpenRegex.lastIndex = cursor;
  }

  out += html.slice(cursor);
  return out;
}

function convertDirectListItemsForTaskList(ulInner: string): {
  convertedInner: string;
  hasDirectTaskItem: boolean;
} {
  const liOpenRegex = /<li\b([^>]*)>/gi;
  let out = '';
  let cursor = 0;
  let hasDirectTaskItem = false;
  let match: RegExpExecArray | null;

  while ((match = liOpenRegex.exec(ulInner)) !== null) {
    const openStart = match.index;
    const attrs = match[1] || '';
    const contentStart = liOpenRegex.lastIndex;
    const closeInfo = findMatchingCloseTag(ulInner, 'li', contentStart);
    if (!closeInfo) {
      break;
    }

    out += ulInner.slice(cursor, openStart);
    const rawItemInner = ulInner.slice(contentStart, closeInfo.closeStart);
    const convertedItemInner = convertMarkedTaskLists(rawItemInner);

    const checkboxMatch = convertedItemInner.match(
      /^\s*(?:<p[^>]*>\s*)?<input([^>]*type=["']checkbox["'][^>]*)>\s*([\s\S]*)$/i,
    );
    if (checkboxMatch) {
      hasDirectTaskItem = true;
      const inputAttrs = checkboxMatch[1] || '';
      const isChecked = /\bchecked\b/i.test(inputAttrs);
      let rest = checkboxMatch[2] || '';

      // Split leading paragraph/inline text from any trailing nested <ul>/<ol>
      const nestedIdx = rest.search(/<(ul|ol)\b/i);
      let labelHtml = nestedIdx >= 0 ? rest.slice(0, nestedIdx) : rest;
      const nestedHtml = nestedIdx >= 0 ? rest.slice(nestedIdx) : '';

      labelHtml = labelHtml
        .replace(/^<p[^>]*>([\s\S]*)<\/p>\s*$/i, '$1')
        .replace(/<\/p>\s*$/i, '')
        .trim();

      out += `<li data-type="taskItem" data-checked="${isChecked ? 'true' : 'false'}"><label><input type="checkbox"${isChecked ? ' checked' : ''}><span></span></label><div><p>${labelHtml}</p>${nestedHtml}</div></li>`;
    } else {
      out += `<li${attrs}>${convertedItemInner}</li>`;
    }

    cursor = closeInfo.closeEnd;
    liOpenRegex.lastIndex = cursor;
  }

  out += ulInner.slice(cursor);
  return { convertedInner: out, hasDirectTaskItem };
}

function convertInlineHtml(fragment: string): string {
  let text = fragment;

  // Wiki links (attribute-order independent)
  text = text.replace(/<a\b([^>]*)>([\s\S]*?)<\/a>/gi, (fullMatch, attrs, inner) => {
    if (/class=["'][^"']*wiki-link[^"']*["']/i.test(attrs)) {
      const titleMatch = attrs.match(/data-note-title=["']([^"']+)["']/i);
      if (titleMatch) {
        return `[[${titleMatch[1]}]]`;
      }
    }
    const hrefMatch = attrs.match(/href=["']([^"']+)["']/i);
    if (hrefMatch) {
      return `[${convertInlineHtml(inner)}](${hrefMatch[1]})`;
    }
    return fullMatch;
  });

  // Images
  text = text.replace(/<img[^>]*>/gi, (imgTag) => {
    const dataSrcMatch = imgTag.match(/data-src=["']([^"']+)["']/i);
    const srcMatch = imgTag.match(/src=["']([^"']+)["']/i);
    const altMatch = imgTag.match(/alt=["']([^"']+)["']/i);
    const src = dataSrcMatch ? dataSrcMatch[1] : (srcMatch ? srcMatch[1] : '');
    const alt = altMatch ? altMatch[1] : 'image';
    return `![${alt}](${src})`;
  });

  // Inline formatting
  text = text.replace(/<(strong|b)\b[^>]*>([\s\S]*?)<\/\1>/gi, '**$2**');
  text = text.replace(/<(em|i)\b[^>]*>([\s\S]*?)<\/\1>/gi, '*$2*');
  text = text.replace(/<(s|strike|del)\b[^>]*>([\s\S]*?)<\/\1>/gi, '~~$2~~');
  text = text.replace(/<u\b[^>]*>([\s\S]*?)<\/u>/gi, '<u>$1</u>');
  text = text.replace(/<mark\b[^>]*>([\s\S]*?)<\/mark>/gi, '==$1==');
  text = text.replace(/<code\b[^>]*>([\s\S]*?)<\/code>/gi, '`$1`');
  text = text.replace(/<br\s*\/?>/gi, '\n');

  return text;
}

function extractNestedLists(liInner: string): {
  ownHtml: string;
  nestedLists: Array<{ tag: 'ul' | 'ol'; attrs: string; inner: string }>;
} {
  const nestedLists: Array<{ tag: 'ul' | 'ol'; attrs: string; inner: string }> = [];
  const listOpenRegex = /<(ul|ol)\b([^>]*)>/gi;
  let ownHtml = '';
  let cursor = 0;
  let match: RegExpExecArray | null;

  while ((match = listOpenRegex.exec(liInner)) !== null) {
    const tag = match[1].toLowerCase() as 'ul' | 'ol';
    const attrs = match[2] || '';
    const openStart = match.index;
    const contentStart = listOpenRegex.lastIndex;
    const closeInfo = findMatchingCloseTag(liInner, tag, contentStart);
    if (!closeInfo) {
      break;
    }

    ownHtml += liInner.slice(cursor, openStart);
    nestedLists.push({
      tag,
      attrs,
      inner: liInner.slice(contentStart, closeInfo.closeStart),
    });
    cursor = closeInfo.closeEnd;
    listOpenRegex.lastIndex = cursor;
  }

  ownHtml += liInner.slice(cursor);
  return { ownHtml, nestedLists };
}

function serializeListBlock(
  tagName: 'ul' | 'ol',
  attrs: string,
  innerHtml: string,
  indent: string,
): string {
  const isOrdered = tagName === 'ol';
  const startMatch = isOrdered ? attrs.match(/\bstart=["']?(\d+)["']?/i) : null;
  let counter = startMatch ? parseInt(startMatch[1], 10) : 1;

  const liOpenRegex = /<li\b([^>]*)>/gi;
  let out = '';
  let cursor = 0;
  let match: RegExpExecArray | null;

  while ((match = liOpenRegex.exec(innerHtml)) !== null) {
    const liAttrs = match[1] || '';
    const contentStart = liOpenRegex.lastIndex;
    const closeInfo = findMatchingCloseTag(innerHtml, 'li', contentStart);
    if (!closeInfo) {
      break;
    }

    const liInner = innerHtml.slice(contentStart, closeInfo.closeStart);
    const { ownHtml, nestedLists } = extractNestedLists(liInner);

    const isTaskItem =
      /data-type=["']taskItem["']/i.test(liAttrs) ||
      /class=["'][^"']*task-list-item[^"']*["']/i.test(liAttrs) ||
      /^\s*(?:<label[^>]*>[\s\S]*?<\/label>\s*)?<input[^>]*type=["']checkbox["']/i.test(ownHtml);

    let marker: string;
    if (isTaskItem) {
      const isChecked =
        /data-checked=["']true["']/i.test(liAttrs) ||
        /<input[^>]*\bchecked\b/i.test(ownHtml);
      marker = isChecked ? '- [x] ' : '- [ ] ';
    } else if (isOrdered) {
      marker = `${counter++}. `;
    } else {
      marker = '- ';
    }

    const childIndent = indent + ' '.repeat(isTaskItem ? 2 : marker.length);

    let cleanOwn = ownHtml;
    if (isTaskItem) {
      cleanOwn = cleanOwn
        .replace(/<label[^>]*>[\s\S]*?<\/label>/gi, '')
        .replace(/<input[^>]*>/gi, '');
    }

    // Separate multiple paragraphs inside a single <li> cleanly
    cleanOwn = cleanOwn
      .replace(/<\/p>\s*<p[^>]*>/gi, '\n')
      .replace(/<\/p>\s*(?=\S)/gi, '\n')
      .replace(/<\/?(p|div|span)[^>]*>/gi, '');

    let itemText = convertInlineHtml(cleanOwn)
      .replace(/<(?!\/?u\b)[^>]+>/gi, '')
      .trim();

    if (itemText.includes('\n')) {
      itemText = itemText
        .split('\n')
        .map((line, idx) => (idx === 0 ? line.trimEnd() : `${childIndent}${line.trim()}`))
        .join('\n');
    }

    out += `${indent}${marker}${itemText}\n`;

    for (const nested of nestedLists) {
      out += serializeListBlock(nested.tag, nested.attrs, nested.inner, childIndent);
    }

    cursor = closeInfo.closeEnd;
    liOpenRegex.lastIndex = cursor;
  }

  return out;
}

function replaceTopLevelLists(html: string): string {
  const listOpenRegex = /<(ul|ol)\b([^>]*)>/gi;
  let out = '';
  let cursor = 0;
  let match: RegExpExecArray | null;

  while ((match = listOpenRegex.exec(html)) !== null) {
    const tag = match[1].toLowerCase() as 'ul' | 'ol';
    const attrs = match[2] || '';
    const openStart = match.index;
    const contentStart = listOpenRegex.lastIndex;
    const closeInfo = findMatchingCloseTag(html, tag, contentStart);
    if (!closeInfo) {
      break;
    }

    out += html.slice(cursor, openStart);
    const inner = html.slice(contentStart, closeInfo.closeStart);
    const serialized = serializeListBlock(tag, attrs, inner, '');
    out += `\n${serialized}\n`;
    cursor = closeInfo.closeEnd;
    listOpenRegex.lastIndex = cursor;
  }

  out += html.slice(cursor);
  return out;
}

export function markdownToHtml(md: string): string {
  if (!md) return '<p></p>';
  try {
    // 1. Pre-process Wiki-links: [[Note Title]] or [[Note Title|Custom Alias]]
    const withWikiLinks = md.replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, title, alias) => {
      const display = (alias || title).trim();
      const target = title.trim();
      return `<a href="#" class="wiki-link" data-note-title="${escapeHtml(target)}">${escapeHtml(display)}</a>`;
    });

    let html = marked.parse(withWikiLinks) as string;

    // 2. Convert marked GFM checklist items into TipTap TaskList / TaskItem schema (nesting-safe)
    html = convertMarkedTaskLists(html);

    return html;
  } catch (e) {
    console.error('Error parsing markdown to HTML:', e);
    return `<p>${escapeHtml(md)}</p>`;
  }
}

export function htmlToMarkdown(html: string): string {
  if (!html) return '';

  let md = html;

  // 1. Protect code blocks first so literal HTML tags inside code never get parsed as lists/blocks
  const codeBlocks: string[] = [];
  md = md.replace(/<pre[^>]*><code[^>]*>([\s\S]*?)<\/code><\/pre>/gi, (_, code) => {
    const unescaped = unescapeHtml(code);
    const token = `@@NOTEBOX_CODE_BLOCK_${codeBlocks.length}@@`;
    codeBlocks.push(`\`\`\`\n${unescaped.trim()}\n\`\`\`\n\n`);
    return token;
  });

  // 2. Tables
  md = md.replace(/<table[^>]*>([\s\S]*?)<\/table>/gi, (_, tableContent) => {
    const rows: string[][] = [];
    const trMatches = tableContent.match(/<tr[^>]*>[\s\S]*?<\/tr>/gi) || [];
    for (const tr of trMatches) {
      const cells: string[] = [];
      const cellMatches = tr.match(/<(th|td)[^>]*>([\s\S]*?)<\/\1>/gi) || [];
      for (const cell of cellMatches) {
        const text = cell.replace(/<[^>]+>/g, '').trim();
        cells.push(text);
      }
      if (cells.length > 0) {
        rows.push(cells);
      }
    }
    if (rows.length === 0) return '';
    let tableMd = '\n';
    rows.forEach((row, i) => {
      tableMd += `| ${row.join(' | ')} |\n`;
      if (i === 0) {
        tableMd += `| ${row.map(() => '---').join(' | ')} |\n`;
      }
    });
    return tableMd + '\n';
  });

  // 3. Blockquotes
  md = md.replace(/<blockquote[^>]*>([\s\S]*?)<\/blockquote>/gi, (_, quote) => {
    const inner = convertInlineHtml(quote)
      .replace(/<p[^>]*>([\s\S]*?)<\/p>/gi, '$1\n')
      .replace(/<(?!\/?u\b)[^>]+>/gi, '')
      .trim();
    return `> ${inner.replace(/\n/g, '\n> ')}\n\n`;
  });

  // 4. Balanced recursive list serialization (<ol>, <ul>, taskList, arbitrary nesting)
  md = replaceTopLevelLists(md);

  // 5. Fallback for any orphaned <li> outside <ul>/<ol>
  md = md.replace(/<li\b([^>]*)>([\s\S]*?)<\/li>/gi, (_, attrs, innerContent) => {
    const isTaskItem =
      /data-type=["']taskItem["']/i.test(attrs) ||
      /class=["'][^"']*task-list-item[^"']*["']/i.test(attrs) ||
      /<input[^>]*type=["']checkbox["']/i.test(innerContent);
    if (isTaskItem) {
      const isChecked =
        /data-checked=["']true["']/i.test(attrs) ||
        /<input[^>]*\bchecked\b/i.test(innerContent);
      const clean = convertInlineHtml(
        innerContent
          .replace(/<label[^>]*>[\s\S]*?<\/label>/gi, '')
          .replace(/<input[^>]*>/gi, '')
          .replace(/<\/?(p|div|span)[^>]*>/gi, ''),
      )
        .replace(/<(?!\/?u\b)[^>]+>/gi, '')
        .trim();
      return `- [${isChecked ? 'x' : ' '}] ${clean}\n`;
    }
    const clean = convertInlineHtml(innerContent.replace(/<\/?(p|div|span)[^>]*>/gi, ''))
      .replace(/<(?!\/?u\b)[^>]+>/gi, '')
      .trim();
    return `- ${clean}\n`;
  });

  // 6. Headings
  md = md.replace(/<h1[^>]*>([\s\S]*?)<\/h1>/gi, (_, c) => `# ${convertInlineHtml(c).replace(/<(?!\/?u\b)[^>]+>/gi, '').trim()}\n\n`);
  md = md.replace(/<h2[^>]*>([\s\S]*?)<\/h2>/gi, (_, c) => `## ${convertInlineHtml(c).replace(/<(?!\/?u\b)[^>]+>/gi, '').trim()}\n\n`);
  md = md.replace(/<h3[^>]*>([\s\S]*?)<\/h3>/gi, (_, c) => `### ${convertInlineHtml(c).replace(/<(?!\/?u\b)[^>]+>/gi, '').trim()}\n\n`);

  // 7. Standalone images inside paragraphs -> keep clean block spacing
  md = md.replace(/<p[^>]*>\s*(<img[^>]*>)\s*<\/p>/gi, (_, imgTag) => {
    return `${convertInlineHtml(imgTag)}\n\n`;
  });

  // 8. Horizontal rules
  md = md.replace(/<hr[^>]*>/gi, '---\n\n');

  // 9. Paragraphs & inline formatting
  md = md.replace(/<p[^>]*>([\s\S]*?)<\/p>/gi, (_, inner) => `${convertInlineHtml(inner)}\n\n`);
  // Top-level TipTap block images (CustomImage inline: false) sit outside <p>
  md = md.replace(/<img[^>]*>/gi, (imgTag) => `\n\n${convertInlineHtml(imgTag)}\n\n`);
  md = convertInlineHtml(md);

  // 10. Strip remaining wrapper / unhandled HTML tags except <u>
  md = md.replace(/<\/?(ul|ol|div|span)[^>]*>/gi, '');
  md = md.replace(/<(?!\/?u\b)[^>]+>/gi, '');

  // 11. Decode HTML entities outside code blocks, then restore code blocks verbatim
  md = unescapeHtml(md);
  md = md.replace(/@@NOTEBOX_CODE_BLOCK_(\d+)@@/g, (_, idx) => codeBlocks[Number(idx)] ?? '');

  return md.replace(/\n{3,}/g, '\n\n').trim();
}
