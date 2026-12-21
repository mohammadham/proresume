#!/usr/bin/env node
// Extracts a knowledge graph of the ProResume Laravel + React codebase.
// Outputs docs/rust-port/project-graph.json and docs/rust-port/PROJECT_GRAPH.md.
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(process.argv[2] || '.');
const OUT = path.join(ROOT, 'docs', 'rust-port');
fs.mkdirSync(OUT, { recursive: true });

const SKIP_DIRS = new Set(['vendor', 'node_modules', '.git', 'target', 'storage', 'tmp', '.freebuff', '.claude', 'docs']);
const walk = (dir, out = []) => {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.isDirectory()) {
      if (SKIP_DIRS.has(e.name)) continue;
      walk(path.join(dir, e.name), out);
    } else out.push(path.join(dir, e.name));
  }
  return out;
};
const rel = (p) => path.relative(ROOT, p).replace(/\\/g, '/');
const all = walk(ROOT);
const php = all.filter((f) => f.endsWith('.php') && !f.endsWith('.blade.php'));
const blades = all.filter((f) => f.endsWith('.blade.php'));
const js = all.filter((f) => /\.(jsx?|tsx?|mjs)$/.test(f) && !f.includes('/frontend/dist/'));
const read = (f) => { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } };

const nodes = new Map();
const edges = [];
const addNode = (id, kind, extra = {}) => { if (!nodes.has(id)) nodes.set(id, { id, kind, ...extra }); return nodes.get(id); };
const addEdge = (from, to, kind, extra = {}) => { if (nodes.has(from) && nodes.has(to)) edges.push({ from, to, kind, ...extra }); };

// ---- Layers -------------------------------------------------------------
const layers = {
  routes: all.filter((f) => rel(f).startsWith('routes/')),
  controllers: all.filter((f) => rel(f).startsWith('app/Http/Controllers/')),
  models: all.filter((f) => rel(f).startsWith('app/Models/')),
  services: all.filter((f) => rel(f).startsWith('app/Services/')),
  middleware: all.filter((f) => rel(f).startsWith('app/Http/Middleware/')),
  helpers: all.filter((f) => rel(f).startsWith('app/Http/Helpers/')),
  mailJobsConsole: all.filter((f) => /^app\/(Mail|Jobs|Events|Listeners|Notifications|Console)\//.test(rel(f))),
  migrations: all.filter((f) => /migrations\/.*\.php$/.test(rel(f))),
  views: blades,
  frontendSpa: all.filter((f) => rel(f).startsWith('frontend/src/')),
  langFiles: all.filter((f) => rel(f).startsWith('resources/lang/') && f.endsWith('.json')),
  config: all.filter((f) => rel(f).startsWith('config/')),
};

// ---- PHP class index ----------------------------------------------------
const classIndex = new Map(); // FQCN -> {file, nodeId}
for (const f of php) {
  const src = read(f);
  const ns = (src.match(/namespace\s+([^;]+);/) || [])[1] || '';
  const cls = (src.match(/(?:class|interface|trait)\s+(\w+)/) || [])[1];
  if (!cls) continue;
  const fq = ns ? `${ns}\\${cls}` : cls;
  const kind = rel(f).startsWith('app/Models/') ? 'model'
    : rel(f).startsWith('app/Http/Controllers/') ? 'controller'
    : rel(f).startsWith('app/Http/Middleware/') ? 'middleware'
    : rel(f).startsWith('app/Services/') ? 'service' : 'class';
  addNode(fq, kind, { file: rel(f), lines: src.split('\n').length });
  classIndex.set(fq, { file: f, nodeId: fq, src });
}

// ---- Route definitions ---------------------------------------------------
const routeFiles = all.filter((f) => /^routes\/.*\.php$/.test(rel(f)));
const routes = [];
for (const f of routeFiles) {
  const src = read(f);
  const lines = src.split('\n');
  // track group prefix/middleware stack (simple brace-depth walker)
  let prefix = '';
  let groupStack = [];
  let braceDepth = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    let m;
    if ((m = line.match(/Route::(?:group|prefix)\(\s*\[?['"]([^'"]*)['"]/)) && !line.includes('domain(')) {
      // prefix only when prefix explicitly
    }
    const pm = line.match(/Route::prefix\(\s*['"]([^'"]+)['"]\s*\)/);
    if (pm) groupStack.push({ prefix: pm[1], depth: braceDepth + (line.match(/\{/g) || []).length });
    if ((m = line.match(/Route::(get|post|put|patch|delete|any|view)\(\s*['"]([^'"]+)['"]\s*,\s*(.+)\)\s*;?\s*$/))) {
      const method = m[1].toUpperCase();
      const uri = m[2];
      let target = m[3].trim();
      let controller = null, action = null;
      let am = target.match(/\[?([A-Za-z0-9_\\]+)::class\s*,\s*['"](\w+)['"]\]?/);
      if (am) { controller = am[1]; action = am[2]; }
      else if ((am = target.match(/['"]([^'"]+)['"]/))) {
        if (am[1].includes('@')) { const [c, a] = am[1].split('@'); controller = c; action = a; }
        else { action = am[1]; }
      }
      let prefixNow = '';
      for (const g of groupStack) if (g.depth <= bracesAt(lines, i)) prefixNow += g.prefix.replace(/^\/|\/$/g, '') + '/';
      let full = ('/' + prefixNow + uri.replace(/^\//, '')).replace(/\/+/g, '/');
      routes.push({ method, uri: full, file: rel(f), line: i + 1, controller, action, raw: target.slice(0, 80) });
    }
    // pop prefix groups whose block ended
    const depthNow = bracesAt(lines, i);
    groupStack = groupStack.filter((g) => g.depth <= depthNow);
  }
}
function bracesAt(lines, idx) {
  let d = 0;
  for (let i = 0; i <= idx; i++) d += (lines[i].match(/\{/g) || []).length - (lines[i].match(/\}/g) || []).length;
  return d;
}

const controllerShort = (c) => {
  if (!c) return null;
  const found = [...classIndex.keys()].find((k) => k.endsWith('\\' + c.replace(/\//g, '\\')) || k === c);
  return found || null;
};
for (const r of routes) {
  r.controller_fq = controllerShort(r.controller);
  if (r.controller_fq) addEdge(r.controller_fq, `route:${r.method} ${r.uri}`, 'handles');
}

// ---- Controller -> Model edges ------------------------------------------
for (const [fq, info] of classIndex) {
  if (info.nodeId.startsWith('route:')) continue;
  const uses = [...info.src.matchAll(/^use\s+(App\\[^;]+);/gm)].map((m) => m[1].trim());
  for (const u of uses) {
    if (classIndex.has(u) && classIndex.get(u).nodeId !== fq) addEdge(fq, u, 'uses');
  }
  const rels = [...info.src.matchAll(/->(belongsTo|hasMany|hasOne|belongsToMany|hasManyThrough)\(\s*['"]([^'"]+)['"]/g)];
  for (const [, kind, target] of rels) {
    const t = target.replace(/^App\\/, 'App\\');
    if (classIndex.has(t)) addEdge(fq, t, kind);
  }
}

// ---- Blade inheritance graph --------------------------------------------
const viewId = (name) => `view:${name.replace(/\./g, '/') + '.blade.php'}`;
const viewFileToName = (f) => rel(f).replace(/^resources\/views\//, '').replace(/\.blade\.php$/, '');
for (const f of blades) addNode(`view:${rel(f).replace(/^resources\/views\//, '')}`, 'view', { file: rel(f) });
for (const f of blades) {
  const src = read(f);
  const self = `view:${rel(f).replace(/^resources\/views\//, '')}`;
  for (const m of src.matchAll(/@(extends|include|includeIf|component|each)\(\s*['"]([^'"]+)['"]/g)) {
    const target = `view:${m[2].replace(/\./g, '/') + '.blade.php'}`;
    if (nodes.has(target)) addEdge(self, target, '@' + m[1]);
  }
  // layout includes rendered from controllers: view('front.index') edges added below
}

// ---- Migration tables ----------------------------------------------------
const tables = new Set();
const migrationTables = {};
for (const f of layers.migrations) {
  const src = read(f);
  const created = [...src.matchAll(/Schema::create\(\s*['"]([^'"]+)['"]/g)].map((m) => m[1]);
  const altered = [...src.matchAll(/Schema::table\(\s*['"]([^'"]+)['"]/g)].map((m) => m[1]);
  migrationTables[rel(f)] = { creates: created, alters: altered };
  for (const t of [...created, ...altered]) tables.add(t);
}
// Base schema from the installer SQL (most tables predate the incremental migrations).
const installerSql = read(path.join(ROOT, 'public/installer/database.sql'));
for (const m of installerSql.matchAll(/CREATE TABLE `([^`]+)`/g)) tables.add(m[1]);
const liveTables = read(path.join(ROOT, 'docs/rust-port/live-tables.txt')).split(/\r?\n/).filter(Boolean);
for (const t of liveTables) tables.add(t);
addNode('db:mysql/proresume', 'database', { tables: tables.size });

// ---- Frontend SPA graph --------------------------------------------------
const apiCalls = [];
for (const f of layers.frontendSpa) {
  const src = read(f);
  const id = `spa:${rel(f)}`;
  addNode(id, 'spa-file', { file: rel(f), lines: src.split('\n').length });
  for (const m of src.matchAll(/from\s+['"](\.[^'"]+)['"]/g)) {
    let target = path.posix.normalize(path.posix.join(path.posix.dirname(rel(f)), m[1]));
    const cand = [target, target + '.js', target + '.jsx'].find((c) => all.some((p) => rel(p) === c));
    if (cand) addEdge(id, `spa:${cand}`, 'imports');
  }
  for (const m of src.matchAll(/['"`](\/api\/front\/[^'"`?]+)/g)) apiCalls.push({ file: rel(f), endpoint: m[1] });
  for (const m of src.matchAll(/api\(\s*['"`]([^'"`]+)['"`]/g)) apiCalls.push({ file: rel(f), endpoint: m[1] });
}

// ---- Stats ---------------------------------------------------------------
const countBy = (arr, fn) => arr.reduce((a, x) => { const k = fn(x); a[k] = (a[k] || 0) + 1; return a; }, {});
const routePrefixes = countBy(routes, (r) => {
  const p = r.uri.split('/').filter(Boolean);
  return '/' + (p[0] || '');
});
const controllerRoutes = countBy(routes.filter((r) => r.controller_fq), (r) => r.controller_fq);
const topControllers = Object.entries(controllerRoutes).sort((a, b) => b[1] - a[1]).slice(0, 20);
const controllerFiles = layers.controllers.map((f) => ({ file: rel(f), lines: read(f).split('\n').length }));
const topByLines = controllerFiles.sort((a, b) => b.lines - a.lines).slice(0, 15);

const graph = {
  generated_at: new Date().toISOString(),
  project: 'ProResume SaaS (Laravel 9 + React SPA branch)',
  branches: ['master (Laravel PHP)', 'react-frontend (Laravel PHP + React public SPA)'],
  stats: {
    php_files: php.length,
    controllers: layers.controllers.length,
    models: layers.models.length,
    migrations: layers.migrations.length,
    blade_views: blades.length,
    routes: routes.length,
    route_files: routeFiles.map(rel),
    db_tables_in_migrations: tables.size,
    db_tables_live_mariadb: 80,
    spa_source_files: layers.frontendSpa.length,
    language_json_files: layers.langFiles.length,
  },
  layers: Object.fromEntries(Object.entries(layers).map(([k, v]) => [k, v.length])),
  route_prefixes: routePrefixes,
  top_controllers_by_routes: topControllers.map(([c, n]) => ({ controller: c, routes: n, file: classIndex.get(c)?.file })),
  top_controllers_by_lines: topByLines,
  tables: [...tables].sort(),
  routes,
  api_calls: [...new Map(apiCalls.map((c) => [c.file + '|' + c.endpoint, c])).values()],
  nodes: [...nodes.values()],
  edges,
  migration_tables: migrationTables,
};
fs.writeFileSync(path.join(OUT, 'project-graph.json'), JSON.stringify(graph, null, 2));

// ---- Markdown report -----------------------------------------------------
const layerRows = Object.entries(layers).map(([k, v]) => `| ${k} | ${v.length} |`).join('\n');
const prefixRows = Object.entries(routePrefixes).sort((a, b) => b[1] - a[1]).map(([p, n]) => `| \`${p}\` | ${n} |`).join('\n');
const topCtrlRows = topControllers.map(([c, n]) => `| \`${c.replace('App\\Http\\Controllers\\', '')}\` | ${n} | \`${classIndex.get(c)?.file}\` |`).join('\n');
const topLineRows = topByLines.map((c) => `| \`${c.file.replace('app/Http/Controllers/', '')}\` | ${c.lines} |`).join('\n');
const modelRows = [...classIndex.entries()].filter(([, i]) => i.nodeId.startsWith('App\\Models\\')).map(([fq, i]) => {
  const rels = edges.filter((e) => e.from === fq && ['belongsTo', 'hasMany', 'hasOne', 'belongsToMany', 'hasManyThrough'].includes(e.kind))
    .map((e) => `${e.kind} → ${e.to.replace('App\\Models\\', '')}`);
  return { model: fq.replace('App\\Models\\', ''), file: rel(i.file), rels };
});
const modelTable = modelRows.map((m) => `| ${m.model} | \`${m.file}\` | ${m.rels.join('<br>') || '—'} |`).join('\n');
const spaTable = layers.frontendSpa.map((f) => `| \`${rel(f)}\` | ${read(f).split('\n').length} |`).join('\n');
const routeGroupTable = [...new Set(routes.map((r) => r.file))].map((f) => `| \`${f}\` | ${routes.filter((r) => r.file === f).length} |`).join('\n');

const md = `# Project Graph — ProResume

> Extracted: ${graph.generated_at} · Source: current branch \`react-frontend\` (same Laravel app as \`master\` + React public SPA)
> Raw graph: [\`project-graph.json\`](./project-graph.json) · Extractor: \`tools/rust-port/extract_graph.mjs\`

The \`graphify\` skill is not installed in this environment, so this graph was extracted with an equivalent static-analysis pass over PHP, Blade, routes, migrations, and the React SPA.

## 1. Size and layers

| Metric | Count |
|---|---:|
| PHP classes/files (app + routes + config) | ${php.length} |
| Controllers | ${layers.controllers.length} |
| Models (incl. \`app/Models/User/*\`) | ${layers.models.length} |
| Migrations (database + updater) | ${layers.migrations.length} |
| Blade views | ${blades.length} |
| Declared routes (parsed from \`routes/*.php\`) | ${routes.length} |
| Routes reported by \`php artisan route:list\` | 842 |
| Tables touched by migrations | ${tables.size} |
| Tables in live MariaDB \`proresume\` | 80 (≈ 1.2M rows incl. 418 timezones, 943 subscribers) |
| React SPA source files | ${layers.frontendSpa.length} (2.7k LOC, React 18 + Vite 5, no UI kit) |
| Language JSON files | ${layers.langFiles.length} (3 namespaces: admin / user / front, 3 locales: en, ar, fa) |
| Third-party payment gateways | 25 online + offline gateways (6 Iranian: ZarinPal, Zibal, IDPay, NextPay, Pay.ir, Bank Mellat) |

| Layer | Files |
|---|---:|
${layerRows}

## 2. Architecture

\`\`\`mermaid
flowchart LR
  subgraph Browser
    SPA["React SPA (public, REACT_FRONT=1)"]
    BLADE["Blade views (admin + user + tenant microsites)"]
  end
  subgraph Laravel["Laravel 9 (PHP 8.3) — current origin"]
    R1["routes/web.php (792 Route calls)"]
    R2["routes/react_front.php (JSON /api/front/* + SPA shell)"]
    R3["routes/payment_gateways.php + routes/api.php (Sanctum v1)"]
    FC["Front\\FrontendController (1850 LOC)"]
    FAC["Front\\FrontApiController (806 LOC JSON mirror)"]
    CO["Front\\CheckoutController (613 LOC)"]
    AD["Admin\\* (50 controllers)"]
    US["User\\* (75 controllers)"]
    PAY["Payment\\* + User\\Payment\\* (25 gateways × 2)"]
    MD["Eloquent models (app/Models)"]
    HL["Helpers (Helper.php, UserPermissionHelper)"]
    VW["406 Blade views + 80 language JSON"]
  end
  DB[("MariaDB proresume — 80 tables")]
  SPA -->|/api/front/*| R2 --> FAC --> MD --> DB
  FAC --> CO --> MD
  SPA -->|HTML shell| R2
  BLADE --> R1 --> FC --> MD
  R1 --> AD --> MD
  R1 --> US --> MD
  R1 --> PAY --> MD
  FC --> VW
  AD --> VW
  US --> VW
  MD --> DB
  HL --> MD
\`\`\`

## 3. Route files and prefixes

| Route file | Declared entries |
|---|---:|
${routeGroupTable}

| First path segment | Routes |
|---|---:|
${prefixRows}

Top controllers by number of route entries:

| Controller | Routes | File |
|---|---:|---|
${topCtrlRows}

## 4. Models and relationships

| Model | File | Relations |
|---|---|---|
${modelTable}

## 5. Biggest controllers (porting hot-spots)

| Controller | Lines |
|---|---:|
${topLineRows}

## 6. React SPA (public site) — already light, becomes the Rust front-end

| File | Lines |
|---|---:|
${spaTable}

SPA calls (deduplicated): ${graph.api_calls.length} references to \`/api/front/*\` endpoints; see \`api_calls\` in the JSON graph.

## 7. Porting implication for Laravel Rust

1. **Shared database**: Rust reads the existing MariaDB schema; PHP keeps ownership of the schema until the Rust migration set is proven on a copy.
2. **Public SPA first**: \`FrontApiController\` is a self-contained JSON mirror (${routes.filter((r) => r.file === 'routes/react_front.php').length} routes) → direct 1:1 port to Rust handlers + raw SQL.
3. **Views cannot be translated mechanically**: 406 Blade views map to either the React SPA (public) or Jinja templates / Inertia pages (admin/user). Port in domain slices.
4. **Payment callbacks**: 25 gateways × (plan + user) are isolated in controller classes; port Iranian gateways first (ZarinPal, Zibal, IDPay, NextPay, Pay.ir, Mellat), keep the rest on PHP until ported.
5. **Auth**: PHP session cookies and Sanctum tokens are not readable by the Rust app; the Rust app issues its own session cookie and accepts/creates Sanctum-compatible tokens in \`personal_access_tokens\` (sha256 hash format).
`;
fs.writeFileSync(path.join(OUT, 'PROJECT_GRAPH.md'), md);
console.log(JSON.stringify({ nodes: graph.nodes.length, edges: graph.edges.length, routes: routes.length, tables: tables.size, out: rel(OUT) }, null, 2));
