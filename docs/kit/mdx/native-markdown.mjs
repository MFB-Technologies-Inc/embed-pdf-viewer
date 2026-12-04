import remarkFrontmatter from 'remark-frontmatter';
import remarkGfm from 'remark-gfm';
import remarkMdx from 'remark-mdx';
import remarkParse from 'remark-parse';
import remarkStringify from 'remark-stringify';
import { unified } from 'unified';

const markdown = () => unified().use(remarkParse).use(remarkGfm).use(remarkFrontmatter, ['yaml']);
const mdx = markdown().use(remarkMdx).use(remarkStringify, { fences: true });

export const parseNativeMarkdown = (source) => markdown().parse(source);
export const parseNativeMdx = (source) => mdx.parse(source);
export const writeNativeMdx = (tree) => mdx.stringify(tree);
export { parse as parseNativeYaml } from 'yaml';
