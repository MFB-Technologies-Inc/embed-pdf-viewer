const sameKey = (module, id) => 'android:' + module + ':' + id;

export function kotlinDocumentation(record, context) {
  const { byId, samples } = context;
  const { module } = record;
  const text = (value) => ({ type: 'text', value });
  const markup = (type, children) => ({ type, children });
  const childNodes = (tag, project) => tag.children.flatMap(project);
  const leaf = (tag) => tag.text ?? tag.children.map(leaf).join('');

  function inline(tag) {
    switch (tag.type) {
      case 'Text':
        return [text(tag.text)];
      case 'CodeInline':
        return [{ type: 'inlineCode', value: leaf(tag) }];
      case 'Br':
        return [{ type: 'break' }];
      case 'A':
      case 'DocumentationLink': {
        const declaration = tag.target?.replace(
          /\/PointingTo(?:Callable|Generic)Parameters\(\d+\)\//,
          '/PointingToDeclaration/',
        );
        // Dokka sometimes leaves the constructor name blank on links inside KDoc.
        const constructor = tag.target?.replace(
          /^([^/]+)\/([^/]+)\/\/(#[^/]*\/PointingTo[^/]+\/)/,
          (_, pkg, owner, signature) =>
            pkg + '/' + owner + '/' + owner.split('.').at(-1) + '/' + signature,
        );
        const name = tag.target?.match(/^([^/]+\/[^/]+\/[^/]+)\/#\/PointingToDeclaration\/$/)?.[1];
        const target =
          [tag.target, constructor, declaration]
            .filter(Boolean)
            .map((id) => byId.get(sameKey(module, id)) ?? byId.get('android:' + id))
            .find(Boolean) ??
          (name && byId.get(sameKey(module, 'callable:' + name)));
        const external = /^https?:/.test(tag.resolved ?? '') ? tag.resolved : undefined;
        const link = tag.type === 'A' ? tag.attributes.href : (target?.url ?? external);
        // Dokka emits no hyperlink for declarations its location provider cannot see.
        if (!link && tag.type === 'DocumentationLink' && tag.resolved === null) {
          return childNodes(tag, inline);
        }
        if (!link) {
          throw new Error(
            'Unresolved Dokka link ' + (tag.target ?? leaf(tag)) + ' (' + tag.resolved + ')',
          );
        }
        return [{ type: 'link', url: link, children: childNodes(tag, inline) }];
      }
      default:
        throw new Error('Unsupported Dokka inline node ' + tag.type);
    }
  }

  function block(tag) {
    switch (tag.type) {
      case 'CustomDocTag':
        return childNodes(tag, block);
      case 'P':
        return [markup('paragraph', childNodes(tag, inline))];
      case 'BlockQuote':
        return [markup('blockquote', childNodes(tag, block))];
      case 'Ul':
      case 'Ol':
        return [
          {
            type: 'list',
            ordered: tag.type === 'Ol',
            children: tag.children.map((item) => {
              if (item.type !== 'Li') throw new Error('Unexpected Dokka list item ' + item.type);
              const blocks = item.children.some(
                (child) => child.type === 'P' || child.type === 'Ul' || child.type === 'Ol',
              );
              const content = blocks
                ? childNodes(item, block)
                : [markup('paragraph', childNodes(item, inline))];
              return markup('listItem', content);
            }),
          },
        ];
      case 'CodeBlock':
        return [{ type: 'code', lang: tag.attributes.lang ?? 'kotlin', value: leaf(tag) }];
      default:
        return [markup('paragraph', inline(tag))];
    }
  }

  return Object.values(record.documentation).flatMap((source) =>
    source.flatMap((section) => {
      if (section.type === 'Sample') {
        const sample = section.compiled ?? samples?.get(section.name);
        if (!sample) throw new Error('Unresolved compiled Dokka sample ' + section.name);
        return [{ type: 'code', lang: 'kotlin', value: sample }];
      }
      const content = block(section.root);
      if (section.type === 'Description') return content;
      const title = section.name ? section.type + ' ' + section.name : section.type;
      return [{ type: 'heading', depth: 3, children: [text(title)] }, ...content];
    }),
  );
}
