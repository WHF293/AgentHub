import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { open as openFileDialog } from '@tauri-apps/plugin-dialog';
import {
  memoryFileDelete,
  memoryFileRename,
  memoryFilesList,
  memoryGlobalList,
  memoryGlobalUnify,
  memoryRead,
  memoryWrite,
  knowledgeList,
  knowledgeCreate,
  knowledgeFileDelete,
  knowledgeFileRename,
  projectImport,
  projectsList,
  revealPath,
  vaultPurge,
  vaultReindex,
  vaultSearch,
  vaultHandoff,
  vaultSetEnabled,
  vaultStatus,
  type MemoryFile,
  type MemoryListItem,
  type ProjectBrief,
  type VaultSearchHit,
  type VaultStatus,
} from '../api';
import { SlidingButtonGroup } from '../common/components/SlidingButtonGroup';
import { LogoMark } from '../common/components/LogoMark';
import { MarkdownView, type HeadingItem } from '../common/components/MarkdownView';
import { toast } from '../stores/ui';

const fmtSize = (n: number) => (n >= 1024 ? `${(n / 1024).toFixed(1)} KB` : `${n} B`);
const TREE_COLLAPSE_KEY = 'agenthub.memoryTreeCollapsed';
const OUTLINE_COLLAPSE_KEY = 'agenthub.memoryOutlineCollapsed';

/** 复制文本到剪贴板：优先 Clipboard API，失败降级 execCommand（WebView2 兜底） */
async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      document.body.removeChild(ta);
      return ok;
    } catch {
      return false;
    }
  }
}

const copyMemoryText = async (text: string) => {
  const ok = await copyTextToClipboard(text);
  toast(ok ? '已复制到剪贴板' : '复制失败，请手动选中文本复制');
};

const openLocalFolder = async (path: string) => {
  try {
    await revealPath(path);
  } catch (e) {
    toast(`打开失败：${e}`);
  }
};

function stepList(steps: string[]) {
  return (
    <div style={{ fontSize: 11.5, color: 'var(--color-text-2)', whiteSpace: 'pre-wrap' }}>
      {steps.map((s, i) => `${i + 1}. ${s}`).join('\n')}
    </div>
  );
}

type Tab = 'global' | 'knowledge' | 'project' | 'search';

/** 页头：标题 + 副标题 + 4 模式 Tab（位于右侧操作按钮之前） */
function MemPageHead({
  tab,
  onTab,
  actions,
}: {
  tab: Tab;
  onTab: (t: Tab) => void;
  actions?: ReactNode;
}) {
  return (
    <div className="mem-head">
      <div className="mem-title">
        <h5>Memory</h5>
        <p>全局记忆（用户级） · 知识库（跨项目踩坑库） · 项目记忆 .ai/ 工作台 · 跨 agent 会话检索</p>
      </div>
      <div className="mem-tabs">
        <SlidingButtonGroup
          options={[
            { value: 'global', label: '全局记忆' },
            { value: 'knowledge', label: '知识库' },
            { value: 'project', label: '项目记忆（.ai）' },
            { value: 'search', label: '会话检索' },
          ]}
          value={tab}
          onChange={(v) => onTab(v as Tab)}
        />
      </div>
      {actions && <div className="mem-actions">{actions}</div>}
    </div>
  );
}

/** 语雀式三栏工作台壳：左目录树（268px）/ 中文档（自适应）/ 右 H1–H3 大纲（214px） */
function MemoWorkspace({
  treeTitle,
  treeSub,
  treeCount,
  search,
  onSearch,
  searchPlaceholder = '搜索文件或项目…',
  tree,
  treeFoot,
  docTopbar,
  docBody,
  docFoot,
  headings,
  activeHeadingId,
  onJumpHeading,
  docScrollRef,
}: {
  treeTitle: string;
  treeSub?: string;
  treeCount?: number | string;
  search: string;
  onSearch: (v: string) => void;
  searchPlaceholder?: string;
  tree: ReactNode;
  treeFoot?: ReactNode;
  docTopbar: ReactNode;
  docBody: ReactNode;
  docFoot?: ReactNode;
  headings: HeadingItem[];
  activeHeadingId: string | null;
  onJumpHeading: (id: string) => void;
  docScrollRef: RefObject<HTMLDivElement | null>;
}) {
  const [treeCollapsed, setTreeCollapsed] = useState(
    () => localStorage.getItem(TREE_COLLAPSE_KEY) === '1',
  );
  const [outlineCollapsed, setOutlineCollapsed] = useState(
    () => localStorage.getItem(OUTLINE_COLLAPSE_KEY) === '1',
  );
  const toggleTree = () =>
    setTreeCollapsed((v) => {
      localStorage.setItem(TREE_COLLAPSE_KEY, v ? '0' : '1');
      return !v;
    });
  const toggleOutline = () =>
    setOutlineCollapsed((v) => {
      localStorage.setItem(OUTLINE_COLLAPSE_KEY, v ? '0' : '1');
      return !v;
    });

  // 滚动文档时高亮当前章节（rAF 节流，滚动容器为中间文档区）
  useEffect(() => {
    const box = docScrollRef.current;
    if (!box || headings.length === 0) return;
    let raf = 0;
    const update = () => {
      raf = 0;
      const top = box.getBoundingClientRect().top + 48;
      let current = headings[0].id;
      for (const h of headings) {
        const el = box.querySelector<HTMLElement>(`[id="${CSS.escape(h.id)}"]`);
        if (el && el.getBoundingClientRect().top <= top) current = h.id;
        else break;
      }
      onJumpHeading(current);
    };
    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(update);
    };
    box.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      box.removeEventListener('scroll', onScroll);
      if (raf) window.cancelAnimationFrame(raf);
    };
  }, [headings, docScrollRef, onJumpHeading]);

  const jumpTo = (id: string) => {
    const box = docScrollRef.current;
    const el = box?.querySelector<HTMLElement>(`[id="${CSS.escape(id)}"]`);
    if (box && el) box.scrollTo({ top: Math.max(0, el.offsetTop - 14), behavior: 'smooth' });
    onJumpHeading(id);
  };

  return (
    <div
      className={`mem-workspace${treeCollapsed ? ' tree-collapsed' : ''}${outlineCollapsed ? ' outline-collapsed' : ''}`}
    >
      <aside className="mem-tree">
        <button type="button" className="mem-rail-btn" title="展开目录" onClick={toggleTree}>
          <span>»</span>
          <span className="mem-rail-label">目录</span>
        </button>
        <div className="mem-tree-top">
          <div className="mem-tree-title">
            <span>{treeTitle}</span>
            {treeCount !== undefined && <span className="count">{treeCount}</span>}
            <span className="sp" />
            {treeSub && <span className="mem-tree-sub">{treeSub}</span>}
            <button type="button" className="mem-pane-toggle" title="收起目录" onClick={toggleTree}>
              «
            </button>
          </div>
          <div className="mem-search-box">
            <span>⌕</span>
            <input
              value={search}
              onChange={(e) => onSearch(e.target.value)}
              placeholder={searchPlaceholder}
              autoComplete="off"
            />
          </div>
        </div>
        <div className="mem-tree-scroll">{tree}</div>
        {treeFoot && <div className="mem-tree-foot">{treeFoot}</div>}
      </aside>

      <article className="mem-doc">
        <div className="mem-doc-topbar">{docTopbar}</div>
        <div className="mem-doc-scroll" ref={docScrollRef}>
          {docBody}
        </div>
        {docFoot && <div className="mem-doc-foot">{docFoot}</div>}
      </article>

      <aside className="mem-outline">
        <button type="button" className="mem-rail-btn" title="展开大纲" onClick={toggleOutline}>
          <span>«</span>
          <span className="mem-rail-label">大纲</span>
        </button>
        <div className="mem-outline-head">
          <b>大纲</b>
          <span className="sp" />
          <span title="滚动时跟随高亮当前章节">≡ 跟随</span>
          <button type="button" className="mem-pane-toggle" title="收起大纲" onClick={toggleOutline}>
            »
          </button>
        </div>
        <div className="mem-outline-body">
          {headings.length === 0 ? (
            <div className="mem-outline-empty">
              当前文档没有 H1–H3 标题。
              <br />
              在 Markdown 中写入 # / ## / ### 即可生成可跳转大纲。
            </div>
          ) : (
            headings.map((h) => (
              <button
                key={h.id}
                type="button"
                title={h.text}
                className={`mem-toc-link lv${h.level}${activeHeadingId === h.id ? ' active' : ''}`}
                onClick={() => jumpTo(h.id)}
              >
                {h.text}
              </button>
            ))
          )}
        </div>
        <div className="mem-outline-foot">
          <span>H1 – H3</span>
          <span>点击跳转</span>
        </div>
      </aside>
    </div>
  );
}

/** G1 全局记忆：默认只读浏览，点【编辑】进入编辑态（取消/保存）；「统一」后双端共写 ~/.agenthub/MEMORY.md */
function GlobalMemory({ tab, onTab }: { tab: Tab; onTab: (t: Tab) => void }) {
  const [files, setFiles] = useState<MemoryFile[] | null>(null);
  const [selected, setSelected] = useState<MemoryFile | null>(null);
  const [content, setContent] = useState('');
  const [savedContent, setSavedContent] = useState('');
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [unifyBusy, setUnifyBusy] = useState(false);
  const [unifySteps, setUnifySteps] = useState<string[] | null>(null);
  const [search, setSearch] = useState('');
  const [headings, setHeadings] = useState<HeadingItem[]>([]);
  const [activeHeadingId, setActiveHeadingId] = useState<string | null>(null);
  const docScrollRef = useRef<HTMLDivElement>(null);

  const loadList = useCallback(async () => {
    try {
      const list = await memoryGlobalList();
      setFiles(list);
      setSelected((prev) => prev ?? list[0] ?? null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  const open = useCallback(async (f: MemoryFile) => {
    setSelected(f);
    setEditing(false);
    setError(null);
    setHeadings([]);
    setActiveHeadingId(null);
    if (docScrollRef.current) docScrollRef.current.scrollTop = 0;
    try {
      const c = await memoryRead(f.path);
      setContent(c);
      setSavedContent(c);
    } catch (e) {
      setContent('');
      setSavedContent('');
      setError(String(e));
    }
  }, []);

  // 首次加载自动选中首个文件，直接呈现文档
  const autoOpenedId = useRef<string | null>(null);
  useEffect(() => {
    if (selected && files?.length && autoOpenedId.current !== selected.id) {
      autoOpenedId.current = selected.id;
      void open(selected);
    }
  }, [files, selected, open]);

  const save = async () => {
    if (!selected) return;
    setError(null);
    try {
      await memoryWrite(selected.path, content, selected.agent === 'zcode');
      toast('已保存（写入前自动快照至 backups/memory/）');
      setEditing(false);
      setSavedContent(content);
      await loadList();
    } catch (e) {
      setError(String(e));
    }
  };

  const runUnify = async () => {
    setUnifyBusy(true);
    setError(null);
    try {
      const steps = await memoryGlobalUnify();
      setUnifySteps(steps);
      toast('全局记忆已统一：各启用端共写 ~/.agenthub/MEMORY.md（详见步骤日志）');
      await loadList();
    } catch (e) {
      setError(String(e));
    } finally {
      setUnifyBusy(false);
    }
  };

  const dirty = content !== savedContent;
  const q = search.trim().toLowerCase();
  const visibleFiles = (files ?? []).filter(
    (f) => !q || f.label.toLowerCase().includes(q) || f.path.toLowerCase().includes(q),
  );

  return (
    <div className="mem-page">
      <MemPageHead
        tab={tab}
        onTab={onTab}
        actions={
          <button
            className="btn p"
            disabled={unifyBusy}
            title="真身 ~/.agenthub/MEMORY.md，双端原路径替换为符号链接（幂等可重跑）"
            onClick={() => void runUnify()}
          >
            {unifyBusy ? '⟳ 统一中…' : '✦ 统一全局记忆'}
          </button>
        }
      />
      <MemoWorkspace
        treeTitle="全局记忆"
        treeSub="~/.agenthub/MEMORY.md"
        treeCount={files?.length}
        search={search}
        onSearch={setSearch}
        searchPlaceholder="搜索 MEMORY 文件…"
        tree={
          files === null ? (
            <div className="mem-skeleton w80" />
          ) : visibleFiles.length === 0 ? (
            <div className="mem-empty">未发现记忆文件</div>
          ) : (
            <>
              <div className="mem-group-label">用户级 MEMORY 文件</div>
              {visibleFiles.map((f) => (
                <div
                  key={f.id}
                  className={`mem-file-item${selected?.id === f.id ? ' on' : ''}`}
                  title={`${f.path}\n${fmtSize(f.size)} · ${f.updated}`}
                  onClick={() => void open(f)}
                >
                  <span className="fi">❑</span>
                  <span className="fname">{f.label}</span>
                  <span className="ftime">{fmtSize(f.size)}</span>
                </div>
              ))}
            </>
          )
        }
        treeFoot={
          unifySteps ? (
            <div style={{ minWidth: 0, width: '100%' }}>
              <div style={{ fontWeight: 700, marginBottom: 4 }}>统一结果</div>
              {stepList(unifySteps)}
            </div>
          ) : (
            <span>共用真身 ~/.agenthub/MEMORY.md</span>
          )
        }
        docTopbar={
          <>
            <div className="mem-crumbs">
              <span>全局记忆</span>
              <span className="sep">/</span>
              <b>{selected?.label ?? '未选择文件'}</b>
            </div>
            <div className="mem-doc-actions">
              <span className="mem-doc-status">
                <span className="dot" />
                {editing ? (dirty ? '编辑中 · 未保存' : '编辑中') : '已保存'}
              </span>
              {editing ? (
                <>
                  <button
                    className="btn gh mem-mini-btn"
                    onClick={() => {
                      setContent(savedContent);
                      setEditing(false);
                      setError(null);
                    }}
                  >
                    取消
                  </button>
                  <button className="btn p mem-mini-btn" onClick={() => void save()}>
                    ✓ 保存
                  </button>
                </>
              ) : (
                <button className="btn p mem-mini-btn" disabled={!selected} onClick={() => setEditing(true)}>
                  ✎ 编辑
                </button>
              )}
              {!editing && selected && (
                <>
                  <button
                    className="btn gh mem-mini-btn"
                    disabled={!content}
                    onClick={() => void copyMemoryText(content)}
                  >
                    ⧉ 复制
                  </button>
                  <button
                    className="btn gh mem-mini-btn"
                    title="在资源管理器中定位该记忆文件"
                    onClick={() => void openLocalFolder(selected.path)}
                  >
                    📁 打开文件夹
                  </button>
                </>
              )}
            </div>
          </>
        }
        docBody={
          <>
            {error && <div className="mem-error" style={{ marginBottom: 12 }}>{error}</div>}
            {!selected ? (
              <div className="mem-empty">
                <span className="ico"><LogoMark size={36} /></span>
                <b>左侧选择要查看的记忆文件</b>
                统一全局记忆后，各启用端共写 ~/.agenthub/MEMORY.md
              </div>
            ) : editing ? (
              <div className="mem-editor-wrap">
                {dirty && <span className="chip warn">编辑中 · 未保存</span>}
                <textarea
                  value={content}
                  autoFocus
                  onChange={(e) => setContent(e.target.value)}
                  spellCheck={false}
                />
                <div className="mem-editor-bar">
                  <span className="sp" />
                  <button
                    className="btn gh"
                    onClick={() => {
                      setContent(savedContent);
                      setEditing(false);
                      setError(null);
                    }}
                  >
                    取消
                  </button>
                  <button className="btn p" onClick={() => void save()}>
                    ✓ 保存
                  </button>
                </div>
              </div>
            ) : (
              <div className="mem-doc-body" key={selected.id}>
                <MarkdownView content={content} onHeadings={setHeadings} />
              </div>
            )}
          </>
        }
        docFoot={
          <>
            <span>编辑前自动快照至 <code>~/.agenthub/backups/memory/</code> · 保存即写回（统一链接自动解析至真身 ~/.agenthub/MEMORY.md）</span>
            <span>{fmtSize(selected?.size ?? 0)}</span>
          </>
        }
        headings={editing ? [] : headings}
        activeHeadingId={activeHeadingId}
        onJumpHeading={setActiveHeadingId}
        docScrollRef={docScrollRef}
      />
    </div>
  );
}

/** G2 项目记忆：v2.6 起 init/sync/蒸馏由 memory-bridge skill 在 agent 会话内执行，
 *  本 Tab 仅保留浏览管理（导入 / .ai/memory 文件级查看·编辑·复制·删除·重命名） */
function ProjectMemory({ tab, onTab }: { tab: Tab; onTab: (t: Tab) => void }) {
  const [projects, setProjects] = useState<ProjectBrief[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [steps, setSteps] = useState<{ path: string; list: string[] } | null>(null);
  // 展开态：同一时间展开一个项目
  const [expanded, setExpanded] = useState<string | null>(null);
  const [files, setFiles] = useState<MemoryListItem[] | null>(null);
  const [filesLoading, setFilesLoading] = useState(false);
  // 文件编辑态（同一时间一个文件）
  const [editPath, setEditPath] = useState<string | null>(null);
  const [editContent, setEditContent] = useState('');
  const [editSaved, setEditSaved] = useState('');
  // 文件查看态：markdown 渲染预览（同一时间一个文件；编辑时收起）
  const [viewPath, setViewPath] = useState<string | null>(null);
  const [viewContent, setViewContent] = useState('');
  const [viewLoading, setViewLoading] = useState(false);
  // 文件重命名态
  const [renamePath, setRenamePath] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [search, setSearch] = useState('');
  const [headings, setHeadings] = useState<HeadingItem[]>([]);
  const [activeHeadingId, setActiveHeadingId] = useState<string | null>(null);
  const docScrollRef = useRef<HTMLDivElement>(null);
  const autoOpened = useRef(false);
  const expandedRef = useRef<string | null>(null);
  useEffect(() => {
    expandedRef.current = expanded;
  }, [expanded]);

  const run = async (label: string, path: string, fn: () => Promise<string[]>) => {
    setBusy(path + label);
    setError(null);
    setMessage(null);
    try {
      const list = await fn();
      setSteps({ path, list });
      setMessage(`${label} 完成`);
      await refresh();
    } catch (e) {
      setError(`${label} 失败：${e}`);
    } finally {
      setBusy(null);
    }
  };

  const viewFile = useCallback(async (f: MemoryListItem) => {
    setRenamePath(null);
    setEditPath(null);
    setViewPath(f.path);
    setViewLoading(true);
    setError(null);
    setHeadings([]);
    setActiveHeadingId(null);
    if (docScrollRef.current) docScrollRef.current.scrollTop = 0;
    try {
      setViewContent(await memoryRead(f.path));
    } catch (e) {
      setError(String(e));
    } finally {
      setViewLoading(false);
    }
  }, []);

  const loadFiles = useCallback(
    async (path: string, autoSelect = false) => {
      setFilesLoading(true);
      setError(null);
      try {
        const list = await memoryFilesList(path);
        setFiles(list);
        if (autoSelect && list.length > 0) await viewFile(list[0]);
      } catch (e) {
        setError(String(e));
        setFiles([]);
      } finally {
        setFilesLoading(false);
      }
    },
    [viewFile],
  );

  const refresh = useCallback(async () => {
    setError(null);
    try {
      const list = await projectsList();
      setProjects(list);
      if (expandedRef.current) void loadFiles(expandedRef.current);
    } catch (e) {
      setError(String(e));
    }
  }, [loadFiles]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // 进入项目记忆：自动展开首个已建 .ai 项目并自动选中首个文件
  useEffect(() => {
    if (autoOpened.current || !projects?.length || expanded) return;
    autoOpened.current = true;
    const first = projects.find((p) => p.ai_ready) ?? projects[0];
    setExpanded(first.path);
    void loadFiles(first.path, true);
  }, [projects, expanded, loadFiles]);

  const toggle = (p: ProjectBrief) => {
    if (expanded === p.path) {
      setExpanded(null);
      setFiles(null);
      setViewPath(null);
      setEditPath(null);
      setRenamePath(null);
      return;
    }
    setExpanded(p.path);
    setFiles(null);
    setViewPath(null);
    setEditPath(null);
    setRenamePath(null);
    void loadFiles(p.path);
  };

  const importProject = async () => {
    const dir = await openFileDialog({
      directory: true,
      multiple: false,
      title: '选择要导入的项目文件夹',
    });
    if (!dir) return;
    await run('导入', String(dir), () => projectImport(String(dir)));
  };

  // ── .ai/memory 文件级操作 ──
  const startEdit = async (f: MemoryListItem) => {
    setRenamePath(null);
    setViewPath(null);
    setError(null);
    try {
      const c = await memoryRead(f.path);
      setEditPath(f.path);
      setEditContent(c);
      setEditSaved(c);
    } catch (e) {
      setError(String(e));
    }
  };

  const saveEdit = async () => {
    if (!editPath) return;
    try {
      await memoryWrite(editPath, editContent, false);
      toast('已保存（写入前自动快照至 backups/memory/）');
      const f = files?.find((x) => x.path === editPath);
      setEditPath(null);
      if (f) await viewFile(f);
      if (expanded) void loadFiles(expanded);
    } catch (e) {
      setError(String(e));
    }
  };

  const copyCurrent = async () => {
    const f = files?.find((x) => x.path === viewPath);
    if (!f) return;
    try {
      const c = await memoryRead(f.path);
      await copyMemoryText(c);
    } catch (e) {
      setError(String(e));
    }
  };

  const deleteFile = async (f: MemoryListItem) => {
    if (
      !window.confirm(
        `确定删除 ${f.name}？（删除前自动备份到 ~/.agenthub/backups/memory/）`,
      )
    ) {
      return;
    }
    try {
      await memoryFileDelete(f.path);
      toast('已删除（备份保留在 backups/memory/，可手动找回）');
      if (viewPath === f.path) {
        setViewPath(null);
        setViewContent('');
        setHeadings([]);
      }
      if (expanded) void loadFiles(expanded);
    } catch (e) {
      setError(String(e));
    }
  };

  const startRename = (f: MemoryListItem) => {
    setEditPath(null);
    setRenamePath(f.path);
    setRenameValue(f.name.replace(/\.md$/i, ''));
  };

  const saveRename = async () => {
    if (!renamePath) return;
    try {
      await memoryFileRename(renamePath, renameValue);
      setRenamePath(null);
      setRenameValue('');
      toast('已重命名');
      if (expanded) void loadFiles(expanded);
      await refresh();
    } catch (e) {
      setError(String(e));
    }
  };

  const q = search.trim().toLowerCase();
  const visibleProjects = (projects ?? []).filter((p) => {
    if (!q) return true;
    if (p.name.toLowerCase().includes(q) || p.path.toLowerCase().includes(q)) return true;
    return expanded === p.path && (files ?? []).some((f) => f.name.toLowerCase().includes(q));
  });
  const activeProject = projects?.find((p) => p.path === expanded);
  const activeFile = files?.find((f) => f.path === viewPath) ?? null;
  const editingFile = files?.find((f) => f.path === editPath) ?? null;
  const renamingFile = files?.find((f) => f.path === renamePath) ?? null;

  return (
    <div className="mem-page">
      <MemPageHead
        tab={tab}
        onTab={onTab}
        actions={
          <>
            {message && <span className="chip ok">{message}</span>}
            <button className="btn gh" onClick={() => void refresh()}>↻ 刷新</button>
            <button className="btn p" onClick={() => void importProject()} disabled={busy !== null}>
              ✦ 导入新项目
            </button>
          </>
        }
      />
      <MemoWorkspace
        treeTitle="项目记忆"
        treeSub=".ai/memory"
        treeCount={projects?.length}
        search={search}
        onSearch={setSearch}
        tree={
          projects === null ? (
            <>
              <div className="mem-skeleton w45" style={{ height: 12 }} />
              <div className="mem-skeleton w80" />
              <div className="mem-skeleton w70" />
              <div className="mem-skeleton w60" />
            </>
          ) : projects.length === 0 || visibleProjects.length === 0 ? (
            <div className="mem-empty">
              <span className="ico">📭</span>
              <b>{projects.length === 0 ? '还没有导入项目' : '没有匹配结果'}</b>
              {projects.length === 0 ? (
                <>
                  点「导入新项目」选择一个本地文件夹，
                  <br />
                  AgentHub 会读取它的 .ai/memory 记忆文件。
                </>
              ) : (
                '换个关键词试试'
              )}
            </div>
          ) : (
            visibleProjects.map((p) => {
              const isOpen = expanded === p.path || Boolean(q);
              const list = (expanded === p.path ? files : null) ?? [];
              const matched = list.filter((f) => !q || f.name.toLowerCase().includes(q));
              return (
                <div key={p.path}>
                  <div
                    className="mem-proj-row"
                    title={`${p.path}\n点击展开/收起 .ai/memory 文件列表`}
                    onClick={() => toggle(p)}
                  >
                    <span className="chev">{isOpen ? '▼' : '▶'}</span>
                    <span className="p-ic">❑</span>
                    <div className="p-meta">
                      <div className="p-name">{p.name}</div>
                      <div className="p-path">{p.path}</div>
                    </div>
                    {p.ai_ready ? (
                      <span className="mem-chip ok">已建 .ai</span>
                    ) : (
                      <span className="mem-chip warn" title="agent 会话内由 memory-bridge skill init">
                        未建 .ai
                      </span>
                    )}
                    <button
                      type="button"
                      className="mem-pane-toggle"
                      title="在资源管理器中打开项目文件夹"
                      onClick={(e) => {
                        e.stopPropagation();
                        void openLocalFolder(p.path);
                      }}
                    >
                      📁
                    </button>
                  </div>
                  {isOpen && (
                    <>
                      <div className="mem-group-label">
                        .ai/memory（{filesLoading ? '…' : matched.length}）
                      </div>
                      {filesLoading && (
                        <>
                          <div className="mem-skeleton w80" />
                          <div className="mem-skeleton w60" />
                        </>
                      )}
                      {!filesLoading && matched.length === 0 && (
                        <div style={{ fontSize: 11, color: 'var(--color-text-3)', padding: '6px 10px 10px', lineHeight: 1.7 }}>
                          暂无记忆文件 —— 各 agent 完成实质工作后按 YYYY-MM-DD-memoryTitle.md 规范记入 .ai/memory/
                        </div>
                      )}
                      {matched.map((f) => (
                        <div
                          key={f.path}
                          className={`mem-file-item${viewPath === f.path && !editPath ? ' on' : ''}`}
                          title={`${f.path}\n${fmtSize(f.size)} · ${f.updated}`}
                          onClick={() => void viewFile(f)}
                        >
                          <span className="fi">❑</span>
                          <span className="fname">{f.name}</span>
                          <span className="ftime">{fmtSize(f.size)}</span>
                        </div>
                      ))}
                    </>
                  )}
                </div>
              );
            })
          )
        }
        treeFoot={
          <button className="btn gh" onClick={() => void importProject()} disabled={busy !== null}>
            ＋ 导入新项目
          </button>
        }
        docTopbar={
          <>
            <div className="mem-crumbs">
              <span>项目记忆</span>
              <span className="sep">/</span>
              <span>{activeProject?.name ?? '—'}</span>
              <span className="sep">/</span>
              <span>.ai / memory</span>
              {activeFile && (
                <>
                  <span className="sep">/</span>
                  <b>{activeFile.name}</b>
                </>
              )}
            </div>
            <div className="mem-doc-actions">
              <span className="mem-doc-status">
                <span className="dot" />
                {viewLoading ? '读取中' : editPath ? (editContent !== editSaved ? '未保存' : '编辑中') : '已保存'}
              </span>
              {activeFile && !editPath && (
                <>
                  <button className="btn p mem-mini-btn" onClick={() => void startEdit(activeFile)}>
                    ✎ 编辑
                  </button>
                  <button className="btn gh mem-mini-btn" onClick={() => void copyCurrent()}>
                    ⧉ 复制
                  </button>
                  <button className="btn gh mem-mini-btn" onClick={() => startRename(activeFile)}>
                    ✏ 重命名
                  </button>
                  <button
                    className="btn gh mem-mini-btn danger-btn"
                    onClick={() => void deleteFile(activeFile)}
                  >
                    🗑 删除
                  </button>
                </>
              )}
            </div>
          </>
        }
        docBody={
          <>
            {error && <div className="mem-error" style={{ marginBottom: 12 }}>{error}</div>}
            {viewLoading ? (
              <div className="mem-doc-body">
                <div className="mem-skeleton w45" style={{ height: 16 }} />
                <div className="mem-skeleton w80" />
                <div className="mem-skeleton w70" />
                <div className="mem-skeleton w60" />
              </div>
            ) : editPath && editingFile ? (
              <div className="mem-editor-wrap">
                {editContent !== editSaved && <span className="chip warn">编辑中 · 未保存</span>}
                <textarea
                  value={editContent}
                  autoFocus
                  onChange={(e) => setEditContent(e.target.value)}
                  spellCheck={false}
                />
                <div className="mem-editor-bar">
                  <span className="sp" />
                  <button
                    className="btn gh"
                    onClick={() => {
                      setEditPath(null);
                      setEditContent('');
                    }}
                  >
                    取消
                  </button>
                  <button className="btn p" onClick={() => void saveEdit()}>
                    ✓ 保存
                  </button>
                </div>
              </div>
            ) : activeFile && viewPath ? (
              <div className="mem-doc-body" key={viewPath}>
                {renamePath === viewPath && renamingFile && (
                  <div className="set-field-row" style={{ marginBottom: 16 }}>
                    <input
                      className="mem-inline-input"
                      value={renameValue}
                      autoFocus
                      onChange={(e) => setRenameValue(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') void saveRename();
                        if (e.key === 'Escape') setRenamePath(null);
                      }}
                      placeholder="新文件名（.md 后缀自动补全）"
                    />
                    <button className="btn p mem-mini-btn" onClick={() => void saveRename()}>
                      ✓ 确定
                    </button>
                    <button className="btn gh mem-mini-btn" onClick={() => setRenamePath(null)}>
                      ✕
                    </button>
                  </div>
                )}
                <MarkdownView content={viewContent} onHeadings={setHeadings} />
              </div>
            ) : steps ? (
              <div className="mem-doc-body">
                <div className="mem-result-card" style={{ padding: 14, marginBottom: 16 }}>
                  <b style={{ fontSize: 12 }}>{steps.path}</b>
                  <div style={{ marginTop: 6 }}>{stepList(steps.list)}</div>
                </div>
                <div className="mem-empty">
                  <span className="ico"><LogoMark size={36} /></span>
                  <b>项目记忆工作台</b>
                  左侧选择 .ai/memory/*.md 文件阅读与编辑；右侧大纲可跳转 H1–H3 章节。
                </div>
              </div>
            ) : (
              <div className="mem-empty">
                <span className="ico"><LogoMark size={36} /></span>
                <b>{activeProject ? '未选择记忆文件' : '还没有展开项目'}</b>
                {activeProject
                  ? '点左侧 .ai/memory 下的文件开始阅读；各 agent 按 YYYY-MM-DD-memoryTitle.md 规范记入。'
                  : '点左侧项目展开 .ai/memory 文件列表，或点「导入新项目」添加本地项目。'}
              </div>
            )}
          </>
        }
        docFoot={
          <>
            <span>编辑前自动快照至 <code>~/.agenthub/backups/memory/</code> · 保存即写回 · init/sync/蒸馏由 memory-bridge skill 在 agent 会话内执行</span>
            <span>{activeFile ? `${fmtSize(activeFile.size)} · ${activeFile.updated}` : '—'}</span>
          </>
        }
        headings={editPath ? [] : headings}
        activeHeadingId={activeHeadingId}
        onJumpHeading={setActiveHeadingId}
        docScrollRef={docScrollRef}
      />
    </div>
  );
}

/** G4 知识库（双层全局记忆之二·知识层）：~/.agenthub/KNOWLEDGE.md 速查索引 + knowledge/<主题>.md 踩坑库
 *  —— 不建链不注入会话，靠常驻层 MEMORY.md 的检索指针按需检索（memory-bridge skill knowledge 子命令同源） */
function KnowledgeBase({ tab, onTab }: { tab: Tab; onTab: (t: Tab) => void }) {
  const [files, setFiles] = useState<MemoryListItem[] | null>(null);
  const [selected, setSelected] = useState<MemoryListItem | null>(null);
  const [content, setContent] = useState('');
  const [savedContent, setSavedContent] = useState('');
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // 新建主题（内联输入；Tauri 无 window.prompt）
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState('');
  // 重命名主题（内联输入；KNOWLEDGE.md 索引不可改名）
  const [renaming, setRenaming] = useState(false);
  const [renameValue, setRenameValue] = useState('');
  const [search, setSearch] = useState('');
  const [headings, setHeadings] = useState<HeadingItem[]>([]);
  const [activeHeadingId, setActiveHeadingId] = useState<string | null>(null);
  const docScrollRef = useRef<HTMLDivElement>(null);

  const loadList = useCallback(async () => {
    try {
      const list = await knowledgeList();
      setFiles(list);
      setSelected((prev) => prev ?? list[0] ?? null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  const open = useCallback(async (f: MemoryListItem) => {
    setSelected(f);
    setEditing(false);
    setRenaming(false);
    setError(null);
    setHeadings([]);
    setActiveHeadingId(null);
    if (docScrollRef.current) docScrollRef.current.scrollTop = 0;
    try {
      const c = await memoryRead(f.path);
      setContent(c);
      setSavedContent(c);
    } catch (e) {
      setContent('');
      setSavedContent('');
      setError(String(e));
    }
  }, []);

  const autoOpenedId = useRef<string | null>(null);
  useEffect(() => {
    if (selected && files?.length && autoOpenedId.current !== selected.path) {
      autoOpenedId.current = selected.path;
      void open(selected);
    }
  }, [files, selected, open]);

  const save = async () => {
    if (!selected) return;
    setError(null);
    try {
      await memoryWrite(selected.path, content, false);
      toast('已保存（写入前自动快照至 backups/memory/）');
      setEditing(false);
      setSavedContent(content);
      await loadList();
    } catch (e) {
      setError(String(e));
    }
  };

  const create = async () => {
    const name = newName.trim();
    if (!name) return;
    setError(null);
    try {
      const p = await knowledgeCreate(name);
      setCreating(false);
      setNewName('');
      toast('主题已创建');
      const fresh = await knowledgeList();
      setFiles(fresh);
      const item = fresh.find((f) => f.path === p);
      if (item) await open(item);
    } catch (e) {
      setError(String(e));
    }
  };

  const startRename = () => {
    if (!selected) return;
    setEditing(false);
    setRenameValue(selected.name.replace(/\.md$/i, ''));
    setRenaming(true);
  };

  const saveRename = async () => {
    if (!selected) return;
    setError(null);
    try {
      const newPath = await knowledgeFileRename(selected.path, renameValue);
      setRenaming(false);
      toast('已重命名');
      const fresh = await knowledgeList();
      setFiles(fresh);
      const item = fresh.find((f) => f.path === newPath);
      if (item) await open(item);
    } catch (e) {
      setError(String(e));
    }
  };

  const deleteSel = async () => {
    if (!selected) return;
    if (
      !window.confirm(
        `确定删除主题「${selected.name}」？（删除前自动备份到 ~/.agenthub/backups/memory/）`,
      )
    ) {
      return;
    }
    setError(null);
    try {
      await knowledgeFileDelete(selected.path);
      toast('已删除（备份保留在 backups/memory/，可手动找回）');
      setSelected(null);
      setContent('');
      setSavedContent('');
      setHeadings([]);
      await loadList();
    } catch (e) {
      setError(String(e));
    }
  };

  const dirty = content !== savedContent;
  const isIndex = selected?.name === 'KNOWLEDGE.md';
  const q = search.trim().toLowerCase();
  const visibleFiles = (files ?? []).filter(
    (f) => !q || f.name.toLowerCase().includes(q) || f.path.toLowerCase().includes(q),
  );

  return (
    <div className="mem-page">
      <MemPageHead
        tab={tab}
        onTab={onTab}
        actions={
          <button
            className="btn p"
            title="新建 knowledge/<主题>.md（跨 ≥2 个项目复用的共性经验）"
            onClick={() => {
              setCreating((v) => !v);
              setNewName('');
            }}
          >
            ✦ 新建主题
          </button>
        }
      />
      <MemoWorkspace
        treeTitle="知识库"
        treeSub="KNOWLEDGE.md + knowledge/"
        treeCount={files?.length}
        search={search}
        onSearch={setSearch}
        searchPlaceholder="搜索知识主题…"
        tree={
          <>
            {creating && (
              <div className="set-field-row" style={{ marginBottom: 8 }}>
                <input
                  className="mem-inline-input"
                  value={newName}
                  autoFocus
                  onChange={(e) => setNewName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void create();
                    if (e.key === 'Escape') setCreating(false);
                  }}
                  placeholder="主题名，如：tauri打包踩坑"
                />
                <button className="btn p mem-mini-btn" onClick={() => void create()}>✓</button>
                <button className="btn gh mem-mini-btn" onClick={() => setCreating(false)}>✕</button>
              </div>
            )}
            <div className="mem-group-label">知识层文件</div>
            {files === null ? (
              <div className="mem-skeleton w80" />
            ) : visibleFiles.length === 0 ? (
              <div className="mem-empty">未发现知识文件</div>
            ) : (
              visibleFiles.map((f) => {
                const idx = f.name === 'KNOWLEDGE.md';
                return (
                  <div
                    key={f.path}
                    className={`mem-file-item${selected?.path === f.path ? ' on' : ''}`}
                    title={`${f.path}\n${fmtSize(f.size)} · ${f.updated}`}
                    onClick={() => void open(f)}
                  >
                    <span className="fi">{idx ? '📌' : '📚'}</span>
                    <span className="fname">{idx ? 'KNOWLEDGE.md（速查索引）' : f.name}</span>
                    <span className="ftime">{fmtSize(f.size)}</span>
                  </div>
                );
              })
            )}
          </>
        }
        treeFoot={<span>知识层不注入会话上下文 —— 常驻层 MEMORY.md 的检索指针按需指向这里。</span>}
        docTopbar={
          <>
            <div className="mem-crumbs">
              <span>知识库</span>
              <span className="sep">/</span>
              <b>{isIndex ? 'KNOWLEDGE.md（速查索引）' : selected?.name ?? '未选择文件'}</b>
            </div>
            <div className="mem-doc-actions">
              <span className="mem-doc-status">
                <span className="dot" />
                {editing ? (dirty ? '编辑中 · 未保存' : '编辑中') : '已保存'}
              </span>
              {selected && !editing && (
                <span className="mem-chip ok">
                  {isIndex ? '速查索引 · 常驻层指针指向这里' : '主题知识 · 不注入会话'}
                </span>
              )}
              {editing ? (
                <>
                  <button
                    className="btn gh mem-mini-btn"
                    onClick={() => {
                      setContent(savedContent);
                      setEditing(false);
                      setError(null);
                    }}
                  >
                    取消
                  </button>
                  <button className="btn p mem-mini-btn" onClick={() => void save()}>
                    ✓ 保存
                  </button>
                </>
              ) : (
                <button className="btn p mem-mini-btn" disabled={!selected} onClick={() => setEditing(true)}>
                  ✎ 编辑
                </button>
              )}
              {!editing && selected && (
                <>
                  <button
                    className="btn gh mem-mini-btn"
                    disabled={!content}
                    onClick={() => void copyMemoryText(content)}
                  >
                    ⧉ 复制
                  </button>
                  <button
                    className="btn gh mem-mini-btn"
                    title="在资源管理器中定位该文件"
                    onClick={() => void openLocalFolder(selected.path)}
                  >
                    📁 打开文件夹
                  </button>
                  {!isIndex && !renaming && (
                    <button className="btn gh mem-mini-btn" onClick={startRename}>
                      ✏ 重命名
                    </button>
                  )}
                  {!isIndex && (
                    <button className="btn gh mem-mini-btn danger-btn" onClick={() => void deleteSel()}>
                      🗑 删除
                    </button>
                  )}
                </>
              )}
            </div>
          </>
        }
        docBody={
          <>
            {error && <div className="mem-error" style={{ marginBottom: 12 }}>{error}</div>}
            {!selected ? (
              <div className="mem-empty">
                <span className="ico"><LogoMark size={36} /></span>
                <b>左侧选择要查看的知识文件</b>
                知识库 = 跨项目踩坑库（KNOWLEDGE.md 索引 + knowledge/ 主题文件）
                <br />
                不注入会话上下文，由各 agent 按常驻层检索指针按需查询
              </div>
            ) : editing ? (
              <div className="mem-editor-wrap">
                {dirty && <span className="chip warn">编辑中 · 未保存</span>}
                <textarea
                  value={content}
                  autoFocus
                  onChange={(e) => setContent(e.target.value)}
                  spellCheck={false}
                />
                <div className="mem-editor-bar">
                  <span className="sp" />
                  <button
                    className="btn gh"
                    onClick={() => {
                      setContent(savedContent);
                      setEditing(false);
                      setError(null);
                    }}
                  >
                    取消
                  </button>
                  <button className="btn p" onClick={() => void save()}>
                    ✓ 保存
                  </button>
                </div>
              </div>
            ) : (
              <div className="mem-doc-body" key={selected.path}>
                {renaming && (
                  <div className="set-field-row" style={{ marginBottom: 16 }}>
                    <input
                      className="mem-inline-input"
                      value={renameValue}
                      autoFocus
                      onChange={(e) => setRenameValue(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') void saveRename();
                        if (e.key === 'Escape') setRenaming(false);
                      }}
                      placeholder="新主题名（.md 后缀自动补全）"
                    />
                    <button className="btn p mem-mini-btn" onClick={() => void saveRename()}>
                      ✓ 确定
                    </button>
                    <button className="btn gh mem-mini-btn" onClick={() => setRenaming(false)}>
                      ✕
                    </button>
                  </div>
                )}
                <MarkdownView content={content} onHeadings={setHeadings} />
              </div>
            )}
          </>
        }
        docFoot={
          <>
            <span>知识层放跨 ≥2 个项目复用的共性经验（坑与修法），单项目经验放该项目 .ai/memory/ · 编辑前自动快照至 backups/memory/</span>
            <span>{fmtSize(selected?.size ?? 0)}</span>
          </>
        }
        headings={editing ? [] : headings}
        activeHeadingId={activeHeadingId}
        onJumpHeading={setActiveHeadingId}
        docScrollRef={docScrollRef}
      />
    </div>
  );
}

/** G3 会话检索（vault 引擎）：跨 agent 会话正文 FTS5 全文索引（默认关，正文只进本地独立索引库） */
function SearchMemory({ tab, onTab }: { tab: Tab; onTab: (t: Tab) => void }) {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [query, setQuery] = useState('');
  const [agentFilter, setAgentFilter] = useState('');
  const [hits, setHits] = useState<VaultSearchHit[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [lastReport, setLastReport] = useState<string | null>(null);

  const loadStatus = useCallback(async () => {
    try {
      setStatus(await vaultStatus());
    } catch (e) {
      setSearchError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  const doSearch = async () => {
    const q = query.trim();
    if (!q) return;
    setSearching(true);
    setSearchError(null);
    try {
      setHits(await vaultSearch(q, agentFilter || undefined, 50));
    } catch (e) {
      setSearchError(String(e));
      setHits(null);
    } finally {
      setSearching(false);
    }
  };

  const toggleEnabled = async () => {
    setBusy(true);
    try {
      const s = await vaultSetEnabled(!(status?.enabled ?? false));
      setStatus(s);
      toast(s.enabled ? '已开启：正在后台构建索引（可先做别的事）' : '已关闭：后台巡检停止，索引保留');
      if (s.enabled) setLastReport('后台索引构建中，完成后可直接检索');
    } catch (e) {
      toast(`操作失败：${e}`);
    } finally {
      setBusy(false);
    }
  };

  const doHandoff = async (h: VaultSearchHit) => {
    try {
      const r = await vaultHandoff(h.session_id, h.agent);
      toast(`交接文档已生成，写入 ${r.written_to === 'project' ? '项目 .ai/handoff/' : 'exports/handoff/'}`);
      setLastReport(`会话交接 → ${r.doc_path}`);
    } catch (e) {
      toast(`交接失败：${e}`);
    }
  };

  const reindex = async () => {
    setBusy(true);
    setSearchError(null);
    try {
      const r = await vaultReindex();
      const errs = r.agents.filter((a) => a.error);
      setLastReport(
        `索引完成：${r.agents.map((a) => `${a.agent} ${a.messages_indexed} 条`).join(' / ') || '无来源'}，` +
          `耗时 ${(r.elapsed_ms / 1000).toFixed(1)}s${errs.length ? `；失败：${errs.map((e) => `${e.agent}: ${e.error}`).join('; ')}` : ''}`,
      );
      await loadStatus();
    } catch (e) {
      setSearchError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const purge = async () => {
    if (!window.confirm('确认销毁会话检索索引？\n\n· 索引库（含全部会话正文副本）将被删除\n· 各 agent 的源会话文件不受任何影响\n· 重新开启检索会自动重建')) return;
    setBusy(true);
    try {
      const msg = await vaultPurge();
      toast(msg);
      setHits(null);
      setLastReport(null);
      await loadStatus();
    } catch (e) {
      toast(`销毁失败：${e}`);
    } finally {
      setBusy(false);
    }
  };

  const fmtDb = (n: number) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${(n / 1024).toFixed(1)} KB`);

  return (
    <div className="mem-page">
      <MemPageHead
        tab={tab}
        onTab={onTab}
        actions={
          status && (
            <>
              <span className={`chip ${status.enabled ? 'ok' : 'off'}`}>
                {status.enabled ? '已开启' : '默认关闭'}
              </span>
              <button className="btn p" disabled={busy} onClick={() => void toggleEnabled()}>
                {status.enabled ? '⏸ 关闭' : '▶ 开启'}
              </button>
              <button className="btn gh" disabled={busy} onClick={() => void reindex()}>
                ⟳ 重建索引
              </button>
              <button className="btn gh danger-btn" disabled={busy} onClick={() => void purge()}>
                🗑 销毁索引
              </button>
            </>
          )
        }
      />
      <div className="mem-search-workspace">
        <aside className="mem-tree">
          <div className="mem-tree-top">
            <div className="mem-tree-title">
              <span>检索范围</span>
              <span className="count">{status?.agents.length ?? 0}</span>
            </div>
          </div>
          <div className="mem-tree-scroll">
            {!status ? (
              <div className="mem-error">{searchError ?? '加载中…'}</div>
            ) : (
              <>
                <div className="mem-group-label">FTS5 全文索引</div>
                <div className="mem-result-card" style={{ margin: '0 6px 10px', fontSize: 11, lineHeight: 1.7 }}>
                  <div style={{ fontWeight: 700, color: 'var(--color-text-1)', marginBottom: 4 }}>
                    <span className={`mem-chip ${status.enabled ? 'ok' : 'off'}`}>
                      {status.enabled ? '已开启' : '默认关闭'}
                    </span>
                  </div>
                  <div style={{ color: 'var(--color-text-3)' }}>
                    正文只写入独立索引库（{fmtDb(status.db_bytes)}），不入 agenthub.db
                  </div>
                </div>
                {status.agents.length > 0 && (
                  <>
                    <div className="mem-group-label">索引规模</div>
                    {status.agents.map((a) => (
                      <div key={a.agent} className={`mem-file-item${agentFilter === a.agent ? ' on' : ''}`} onClick={() => setAgentFilter(agentFilter === a.agent ? '' : a.agent)}>
                        <span className="fi">☑</span>
                        <span className="fname">{a.agent}</span>
                        <span className="ftime">{a.sessions} / {a.messages}</span>
                      </div>
                    ))}
                  </>
                )}
                {lastReport && (
                  <>
                    <div className="mem-group-label">最近报告</div>
                    <div style={{ padding: '0 10px', fontSize: 10.5, color: 'var(--color-text-3)', lineHeight: 1.7 }}>
                      {lastReport}
                    </div>
                  </>
                )}
              </>
            )}
          </div>
          <div className="mem-tree-foot">隐私边界：源会话文件零改动</div>
        </aside>
        <div className="mem-search-main">
          <div
            className="mem-result-card"
            style={{ padding: 12, fontSize: 11.5, lineHeight: 1.9, color: 'var(--color-text-2)', marginBottom: 14 }}
          >
            <b style={{ fontSize: 12, color: 'var(--color-text-1)' }}>跨 agent 会话检索</b>
            <div>
              · 检索范围：各已启用 agent 的<b>本地会话正文</b>（ZCode / WorkBuddy / Claude Code），FTS5 全文索引，按【相关度】排序。
            </div>
            {status && (
              <div>
                · 隐私边界：正文只写入独立索引库（<code>{status.db_path}</code>，当前 {fmtDb(status.db_bytes)}），
                <b>不入 agenthub.db、不回传任何远端</b>；关闭后后台巡检停止，「销毁索引」彻底删除，源会话文件零改动。
              </div>
            )}
          </div>

          <div className="set-field-row" style={{ marginBottom: 10, flexWrap: 'nowrap' }}>
            <input
              className="mem-inline-input"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void doSearch();
              }}
              placeholder="检索全部会话正文，如：memory 水位 / sqlite WAL / vault 设计…"
            />
            <select
              value={agentFilter}
              onChange={(e) => setAgentFilter(e.target.value)}
              style={{
                fontSize: 12,
                padding: '6px 8px',
                border: '1px solid var(--color-border)',
                borderRadius: 8,
                background: 'var(--color-surface)',
                color: 'var(--color-text-2)',
              }}
            >
              <option value="">全部 agent</option>
              {(status?.agents ?? []).map((a) => (
                <option key={a.agent} value={a.agent}>
                  {a.agent}
                </option>
              ))}
            </select>
            <button className="btn p" disabled={searching || !query.trim()} onClick={() => void doSearch()}>
              {searching ? '检索中…' : '🔍 检索'}
            </button>
          </div>

          {searchError && <div className="chip warn" style={{ fontSize: 11 }}>{searchError}</div>}

          {hits !== null && hits.length === 0 && (
            <div style={{ fontSize: 12, color: 'var(--color-text-3)', padding: 12 }}>
              无命中（索引未建或换个关键词试试）
            </div>
          )}

          {(hits ?? []).map((h, i) => (
            <div key={`${h.agent}-${h.session_id}-${i}`} className="mem-result-card">
              <div className="flex items-center" style={{ gap: 8, flexWrap: 'wrap' }}>
                <span className="mem-chip ink">{h.agent}</span>
                <b style={{ fontSize: 12, minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {h.title || h.session_id}
                </b>
                {h.cwd && (
                  <span style={{ fontSize: 10.5, color: 'var(--color-text-3)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {h.cwd}
                  </span>
                )}
                <span style={{ flex: 1 }} />
                <span style={{ fontSize: 10.5, color: 'var(--color-text-3)' }}>
                  {h.ts ?? h.updated_at ?? ''} · {h.message_count} 条消息 ·{' '}
                  {h.presence === 'present' ? '源文件在' : '⚠ 源已缺失'}
                </span>
                <button className="btn gh mem-mini-btn" onClick={() => void doHandoff(h)}>
                  🤝 交接
                </button>
                <button
                  className="btn gh mem-mini-btn"
                  onClick={() => void openLocalFolder(h.file_path.split('#')[0])}
                >
                  📂 源
                </button>
              </div>
              <div
                style={{
                  marginTop: 6,
                  fontSize: 11.5,
                  lineHeight: 1.7,
                  color: 'var(--color-text-2)',
                  background: 'var(--color-code-bg)',
                  borderRadius: 8,
                  padding: '6px 10px',
                  maxHeight: 160,
                  overflowY: 'auto',
                  whiteSpace: 'pre-wrap',
                  wordBreak: 'break-all',
                }}
              >
                {h.snippet.split(/(【[^】]*】)/).map((seg, j) =>
                  seg.startsWith('【') && seg.endsWith('】') ? <mark key={j}>{seg.slice(1, -1)}</mark> : <span key={j}>{seg}</span>,
                )}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

/** M6 Memory 岛 —— 语雀式三栏工作台：全局记忆 / 知识库 / 项目记忆 .ai/ / 会话检索 */
export function MemoryPage() {
  const [tab, setTab] = useState<Tab>('project');
  return tab === 'global' ? (
    <GlobalMemory tab={tab} onTab={setTab} />
  ) : tab === 'knowledge' ? (
    <KnowledgeBase tab={tab} onTab={setTab} />
  ) : tab === 'project' ? (
    <ProjectMemory tab={tab} onTab={setTab} />
  ) : (
    <SearchMemory tab={tab} onTab={setTab} />
  );
}
