import { useEffect, useMemo, useRef, type ComponentPropsWithoutRef } from 'react';
import ReactMarkdown, { type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import './markdown.css';

export interface HeadingItem {
  level: 1 | 2 | 3;
  text: string;
  id: string;
}

/** 稳定 slug：同文本按出现次序追加序号，保证锚点唯一 */
function slugOf(text: string, level: 1 | 2 | 3): string {
  const base =
    text
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s-]/gu, '')
      .trim()
      .replace(/\s+/g, '-') || `section-${level}`;
  return `md-${base}`;
}

/** 预扫描 H1–H3（跳过围栏代码块），产出与渲染 DOM 一致的有序大纲与 id */
function parseHeadings(content: string): HeadingItem[] {
  const used: Record<string, number> = {};
  const out: HeadingItem[] = [];
  let inFence = false;
  for (const line of content.split(/\r?\n/)) {
    if (/^\s*(```|~~~)/.test(line)) {
      inFence = !inFence;
      continue;
    }
    if (inFence) continue;
    const m = /^(#{1,3})\s+(.+?)\s*#*\s*$/.exec(line);
    if (!m) continue;
    const level = m[1].length as 1 | 2 | 3;
    const text = m[2].replace(/[*_`~[\]()]/g, '').trim();
    const base = slugOf(text, level);
    const n = used[base] ?? 0;
    used[base] = n + 1;
    out.push({ level, text, id: n === 0 ? base : `${base}-${n + 1}` });
  }
  return out;
}

/** 记忆文件 Markdown 渲染（GFM 表格/任务列表；不渲染内联 HTML，天然防注入）
 *  可选 onHeadings 回传 H1–H3 大纲，无该回调的调用方保持原行为 */
export function MarkdownView({
  content,
  onHeadings,
}: {
  content: string;
  onHeadings?: (headings: HeadingItem[]) => void;
}) {
  const headings = useMemo(() => parseHeadings(content), [content]);
  // 每次渲染重置游标：id 与大纲严格一一对应，且不受 StrictMode / 重渲染影响
  const cursor = useRef(0);
  cursor.current = 0;
  const components = useMemo(() => {
    const make = (level: 1 | 2 | 3) =>
      function Heading({ children, node, ...rest }: ComponentPropsWithoutRef<'h1'> & { node?: unknown }) {
        void node;
        const item = headings[cursor.current++];
        const Tag = `h${level}` as 'h1' | 'h2' | 'h3';
        return (
          <Tag id={item?.id} {...rest}>
            {children}
          </Tag>
        );
      };
    return { h1: make(1), h2: make(2), h3: make(3) } as Components;
  }, [headings]);

  useEffect(() => {
    if (onHeadings) onHeadings(headings);
  }, [headings, onHeadings]);

  return (
    <div className="md-view">
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>
        {content}
      </ReactMarkdown>
    </div>
  );
}
