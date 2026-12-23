import path from 'node:path';

const APPLE_ROOT = 'platforms/apple/EmbedPDF/';
const ANDROID_ROOT = 'platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/';
const DOTNET_ROOT = 'platforms/dotnet/samples/EmbedPDF.Docs.Samples/';

function deindent(lines) {
  const nonempty = lines.filter((line) => line.trim());
  const indent = nonempty.length
    ? Math.min(...nonempty.map((line) => line.match(/^\s*/)[0].length))
    : 0;
  return lines
    .map((line) => line.slice(indent))
    .join('\n')
    .replace(/^\n+|\n+$/g, '');
}

function regionOf(source, name, platform) {
  const lines = source.split('\n');
  const opening =
    platform === 'dotnet' ? /^\s*#region\s+(.+?)\s*$/ : /^\s*\/\/\s*region\s+(.+?)\s*$/;
  const closing = platform === 'dotnet' ? /^\s*#endregion\b/ : /^\s*\/\/\s*endregion\b/;
  const starts = lines.flatMap((line, i) => (line.match(opening)?.[1] === name ? [i] : []));
  if (starts.length !== 1)
    throw new Error('Expected one sample region ' + name + ', found ' + starts.length);

  const start = starts[0];
  const body = [];
  let depth = 1;
  for (const line of lines.slice(start + 1)) {
    if (opening.test(line)) {
      depth += 1;
    } else if (closing.test(line)) {
      depth -= 1;
      if (depth === 0) return deindent(body);
    } else {
      body.push(line);
    }
  }
  throw new Error('Unclosed sample region ' + name);
}

/** A Swift snippet's visible lines, or those of one slice: `// snippet.<name>` to `// snippet.end`. */
function swiftSnippet(source, slice) {
  let visible = true;
  let current;
  let found = 0;
  const result = [];
  // SwiftPM treats the initial comment block as the snippet's explanation.
  const lines = source.split('\n');
  let start = 0;
  while (
    start < lines.length &&
    /^\s*(?:\/\/|$)/.test(lines[start]) &&
    !/^\s*\/\/\s*snippet\.(?:hide|show)\b/.test(lines[start])
  ) {
    start += 1;
  }
  for (const line of lines.slice(start)) {
    if (/^\s*\/\/\s*snippet\.hide\s*$/.test(line)) visible = false;
    else if (/^\s*\/\/\s*snippet\.show\s*$/.test(line)) visible = true;
    else if (/^\s*\/\/\s*snippet\.[\w-]+\s*$/.test(line)) {
      const name = line.trim().split('.')[1];
      current = name === 'end' ? undefined : name;
      if (slice && current === slice) found += 1;
    } else if (visible && (!slice || current === slice)) result.push(line);
  }
  if (slice) {
    if (found !== 1)
      throw new Error('Expected one Swift snippet slice ' + slice + ', found ' + found);
    return deindent(result);
  }
  return result.join('\n').replace(/^\n+|\n+$/g, '');
}

export function sampleFor(selector, page, read) {
  const [file, region] = selector.split('#');
  const { platform } = page;
  if (platform === 'apple') {
    if (!file.startsWith('EmbedPDF/Snippets/'))
      throw new Error('Invalid Swift snippet path ' + selector);
    const source = path.posix.normalize(APPLE_ROOT + file.slice('EmbedPDF/'.length) + '.swift');
    if (!source.startsWith(APPLE_ROOT + 'Snippets/'))
      throw new Error('Snippet outside Swift sample root ' + selector);
    return { language: 'swift', code: swiftSnippet(read(source), region) };
  }
  if (!region) throw new Error('Missing named region in ' + selector);
  const source =
    platform === 'android'
      ? ANDROID_ROOT + file
      : path.posix.normalize(path.posix.join(path.posix.dirname(page.source), file));
  const allowed = platform === 'android' ? ANDROID_ROOT : DOTNET_ROOT;
  if (!path.posix.normalize(source).startsWith(allowed))
    throw new Error('Snippet outside sample root ' + selector);
  return {
    language: platform === 'android' ? 'kotlin' : 'csharp',
    code: regionOf(read(source), region, platform),
  };
}
