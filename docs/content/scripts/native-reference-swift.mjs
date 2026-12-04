export function swiftDocumentation(record, context) {
  const { documentation, references } = record;
  const { byId } = context;
  const node = (type, children) => ({ type, children });
  const text = (value) => ({ type: 'text', value });
  const heading = (value, depth = 3) => ({ type: 'heading', depth, children: [text(value)] });

  function reference(identifier) {
    const path = identifier.split('/documentation/')[1];
    const target = byId.get('apple:' + identifier) ?? byId.get('apple:path:' + path);
    if (target) return { ...target, title: references[identifier]?.title ?? target.title };
    const original = references[identifier];
    const alias =
      original?.type === 'unresolvable' ? byId.get('apple:binding:' + original.title) : undefined;
    if (alias) return { ...alias, title: original.title };
    if (
      original?.type === 'unresolvable' &&
      /^(Swift|Foundation|SwiftUI|UIKit|AppKit|CoreGraphics|CoreFoundation|Combine|Observation|SwiftUICore)\./.test(
        original.title,
      )
    ) {
      return { title: original.title };
    }
    if (original?.url && /^https?:/.test(original.url))
      return { url: original.url, title: original.title };
    throw new Error('Unresolved DocC reference ' + identifier);
  }

  function inline(item) {
    switch (item.type) {
      case 'text':
        return text(item.text);
      case 'codeVoice':
        return { type: 'inlineCode', value: item.code };
      case 'emphasis':
      case 'strong':
        return node(item.type, item.inlineContent.map(inline));
      case 'reference': {
        const target = reference(item.identifier);
        const label = item.overridingTitleInlineContent?.map(inline) ?? [
          text(item.overridingTitle ?? target.title),
        ];
        return target.url
          ? { type: 'link', url: target.url, children: label }
          : text(label.map((part) => part.value).join(''));
      }
      default:
        throw new Error('Unsupported DocC inline node ' + item.type);
    }
  }

  function block(item) {
    switch (item.type) {
      case 'paragraph':
        return node('paragraph', item.inlineContent.map(inline));
      case 'heading':
        return heading(item.text, Math.min(item.level + 1, 6));
      case 'codeListing':
        return { type: 'code', lang: item.syntax ?? 'swift', value: item.code.join('\n') };
      case 'aside':
        return node('blockquote', item.content.map(block));
      case 'table':
        return {
          type: 'table',
          align: item.alignments ?? undefined,
          children: item.rows.map((row) =>
            node(
              'tableRow',
              row.map((cell) => {
                if (cell.length !== 1 || cell[0].type !== 'paragraph') {
                  throw new Error('Unsupported DocC table cell structure');
                }
                return node('tableCell', cell[0].inlineContent.map(inline));
              }),
            ),
          ),
        };
      case 'unorderedList':
      case 'orderedList':
        return {
          type: 'list',
          ordered: item.type === 'orderedList',
          start: item.start ?? null,
          children: item.items.map((entry) => node('listItem', entry.content.map(block))),
        };
      default:
        throw new Error('Unsupported DocC block ' + item.type);
    }
  }

  const prose = [];
  if (record.availability?.length) {
    const platforms = record.availability.map((platform) => {
      const state = [
        platform.name,
        platform.introducedAt,
        platform.beta && '(Beta)',
        platform.unavailable && '(Unavailable)',
        platform.deprecated &&
          '(Deprecated' + (platform.deprecatedAt ? ' in ' + platform.deprecatedAt : '') + ')',
        platform.renamed && 'Renamed to ' + platform.renamed,
        platform.message,
      ].filter(Boolean);
      return state.join(' ');
    });
    prose.push(node('paragraph', [text(platforms.join(' · '))]));
  }
  if (documentation.abstract?.length)
    prose.push(node('paragraph', documentation.abstract.map(inline)));
  if (documentation.deprecationSummary?.length) {
    prose.push(heading('Deprecation'), ...documentation.deprecationSummary.map(block));
  }
  for (const section of documentation.sections ?? []) {
    if (section.kind === 'parameters') {
      for (const parameter of section.parameters) {
        prose.push(heading(parameter.name), ...parameter.content.map(block));
      }
    } else if (section.content) {
      prose.push(...section.content.map(block));
    } else if (section.kind === 'mentions') {
      if (section.mentions?.length) {
        prose.push(heading('Mentioned in'), topicLinks(section.mentions));
      }
    } else {
      throw new Error('Unsupported DocC section ' + section.kind);
    }
  }
  function topicLinks(identifiers) {
    const items = identifiers.map((identifier) => {
      const target = reference(identifier);
      const label = text(target.title);
      const content = target.url ? { type: 'link', url: target.url, children: [label] } : label;
      return node('listItem', [node('paragraph', [content])]);
    });
    return { type: 'list', ordered: false, children: items };
  }

  const groups = [
    ...(documentation.topicSections ?? []),
    ...(documentation.relationshipsSections ?? []),
    ...(documentation.seeAlsoSections ?? []),
  ];
  for (const group of groups) {
    if (group.title) prose.push(heading(group.title));
    if (group.identifiers?.length) prose.push(topicLinks(group.identifiers));
  }
  return prose;
}
