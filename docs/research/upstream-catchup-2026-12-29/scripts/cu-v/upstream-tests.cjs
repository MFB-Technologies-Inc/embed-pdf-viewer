// upstream-tests.cjs [base] [target]: every test upstream added (+), changed (~) or removed (-), by file.
// Parses the files, so a title below the rows of `it.each([...])` or `describe.each` is found too.
const { createRequire } = require('node:module');
const { execFileSync } = require('node:child_process');
const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
const ts = createRequire(`${root}/tooling/plugin-conformance/package.json`)('typescript');

const [base = '401af2f8db', target = 'upstream-b220b1d59a'] = process.argv.slice(2);
const git = (...args) =>
  execFileSync('git', args, {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1e9,
    stdio: ['ignore', 'pipe', 'ignore'],
  });
const show = (rev, file) => {
  try {
    return git('show', `${rev}:${file}`);
  } catch {
    return '';
  }
};

/** `it` of `it.each(rows)(...)`, `describe` of `describe.skipIf(x)(...)`. */
const callee = (node) => {
  for (;;) {
    if (ts.isIdentifier(node)) return node.text;
    if (ts.isPropertyAccessExpression(node) || ts.isCallExpression(node)) node = node.expression;
    else if (ts.isTaggedTemplateExpression(node)) node = node.tag;
    else return '';
  }
};

const testsOf = (source, file) => {
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  const found = new Map();
  const visit = (node, groups) => {
    if (ts.isCallExpression(node) && node.arguments.length >= 2) {
      const kind = callee(node.expression);
      const title = node.arguments[0];
      const runs = node.arguments.some((a) => ts.isArrowFunction(a) || ts.isFunctionExpression(a));
      if (runs && !ts.isArrayLiteralExpression(title) && /^(it|test|describe)$/.test(kind)) {
        const text = ts.isStringLiteralLike(title) ? title.text : title.getText(tree);
        const rows = node.expression.getText(tree);
        if (kind === 'describe') {
          ts.forEachChild(node, (child) => visit(child, [...groups, { text, rows }]));
          return;
        }
        const path = [...groups.map((g) => g.text), text].join(' > ');
        let key = path;
        for (let i = 1; found.has(key); i++) key = `${path}#${i}`;
        found.set(key, {
          text,
          line: tree.getLineAndCharacterOfPosition(title.getStart(tree)).line + 1,
          body: `${groups.map((g) => g.rows)}${node.getText(tree)}`.replace(/\s+/g, ' '),
        });
      }
    }
    ts.forEachChild(node, (child) => visit(child, groups));
  };
  visit(tree, []);
  return found;
};

const files = git('diff', '--name-only', base, target)
  .trim()
  .split('\n')
  .filter((f) => /\.(test|spec)\.[cm]?tsx?$|\/conformance\/run\w+\.ts$/.test(f));
for (const file of files) {
  const before = testsOf(show(base, file), file);
  const after = testsOf(show(target, file), file);
  const lines = [];
  for (const [key, { text, line, body }] of after) {
    if (before.get(key)?.body !== body) lines.push(`${before.has(key) ? '~' : '+'} ${line} ${text}`);
  }
  for (const [key, { text }] of before) if (!after.has(key)) lines.push(`- ${text}`);
  console.log(`## ${file}${lines.length ? '' : ' (helpers only)'}`);
  for (const line of lines) console.log(`  ${line}`);
}
